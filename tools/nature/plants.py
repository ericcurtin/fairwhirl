# SPDX-License-Identifier: Apache-2.0
"""Build plants/*.glb, their textures and plants.json from the rendered leaf cards.
python3 plants.py [name prefix...]"""
import json, os, sys, zlib
import numpy as np
from PIL import Image
from common import *
from glb import Glb

P = f"{OUT}/plants"
UP = np.array([0, 1.0, 0])


def nrm(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


# ---------- textures ----------
def leaf_texture(sp):
    """Straight alpha, colour spread into the clear areas, alpha a little fat so mips keep their cover."""
    from scipy.ndimage import distance_transform_edt, gaussian_filter
    a = np.load(f"{TMP}/cards/{sp}.npy")
    al = np.clip(a[..., 3], 0, 1)
    rgb = a[..., :3] / np.maximum(al, 1e-3)[..., None]
    solid = al > 0.6
    i = distance_transform_edt(~solid, return_distances=False, return_indices=True)
    rgb = rgb[i[0], i[1]]
    far = np.stack([gaussian_filter(rgb[..., k], 6) for k in range(3)], -1)
    d = distance_transform_edt(~solid)[..., None]
    rgb = rgb + (far - rgb) * np.clip(d / 6, 0, 1)
    al = np.clip(gaussian_filter(al, 0.7) * 1.35, 0, 1)
    k = TINT.get(sp, 1.0)
    os.makedirs(f"{P}/tex", exist_ok=True)
    im = np.dstack([srgb(np.clip(rgb * k, 0, 1)), al])
    save(f"{P}/tex/{sp}_leaves.png", im)
    return f"tex/{sp}_leaves.png"


TINT = {"cypress": np.array([1.75, 1.42, 1.0]), "pine": np.array([1.12, 1.03, 0.9]), "jacaranda": np.array([1.75, 1.55, 1.18]), "bougainvillea": np.array([1.15, 1.3, 1.1]), "blossom": np.array([1.18, 1.22, 1.20])}
BARK = {
    # name: (scan, target colour, contrast, keep hue)
    "pine": ("pine_bark", "9a6e50", 0.8, 0.7), "oak": ("jolcham_oak_bark_01", "81705a", 0.7, 0.3),
    "olive": ("bark_willow", "91846c", 0.7, 0.3), "smooth": ("japanese_camphor_bark", "917c65", 0.8, 0.4),
    "cherry": ("sakura_bark", "75594a", 0.8, 0.5), "palm": ("palm_bark", "9c8364", 0.75, 0.4), "fanpalm": ("palm_tree_bark", "a08f76", 0.8, 0.4),
}


def bark_texture(b):
    from ground import ph, recolour, even, flat_n
    c, n = f"{P}/tex/{b}_bark_c.jpg", f"{P}/tex/{b}_bark_n.jpg"
    if not os.path.exists(c):
        s, t, k, h = BARK[b]
        m = ph(s, 512)
        save(c, srgb(recolour(even(m["c"], 90), t, k, h) * (0.55 + 0.45 * m["ao"][..., None])), 86)
        save(n, flat_n(m["n"], 1.0), 86)
    return f"tex/{b}_bark_c.jpg", f"tex/{b}_bark_n.jpg"


# ---------- geometry ----------
class Geo:
    def __init__(s):
        s.p, s.k = [], 0

    def add(s, v, n, uv, c, f):
        s.p.append((v, n, uv, c, f + s.k)); s.k += len(v)

    def get(s):
        if not s.p:
            return None
        return dict(zip(("v", "n", "uv", "c", "f"), (np.concatenate([q[i] for q in s.p]) for i in range(5))))


def curve(pts, n):
    """Catmull-Rom through pts, n samples."""
    p = np.asarray(pts, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    t = np.linspace(0, len(p) - 3 - 1e-6, n)
    i = t.astype(int)
    u = (t - i)[:, None]
    a, b, c, d = p[i], p[i + 1], p[i + 2], p[i + 3]
    return 0.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - d) * u ** 2 + (3 * b - a - 3 * c + d) * u ** 3)


def tube(g, q, r, sides, phase=0.0, vs=1.0, us=1, flare=0, rng=None, cap=False):
    """Swept tube; bark V runs along the branch."""
    n = len(q)
    t = nrm(np.gradient(q, axis=0))
    a = nrm(np.cross(t[0], [0.3, 0.1, 1.0]))
    A = []
    for k in range(n):
        a = nrm(a - t[k] * (a @ t[k]))
        A.append(a)
    A = np.array(A)
    B = np.cross(t, A)
    w = np.linspace(0, 2 * np.pi, sides + 1)
    R = np.broadcast_to(np.asarray(r, float), n)[:, None] * np.ones(sides + 1)
    if flare:
        h = np.linspace(0, 1, n)[:, None]
        R = R * (1 + flare * np.exp(-h * 14) * (0.55 + 0.45 * np.cos(w * 5 + 1.3)))
        R = R * (1 + 0.07 * np.cos(w * 3 + h * 5) + 0.05 * np.cos(w * 2 - h * 7))
    d = A[:, None] * np.cos(w)[None, :, None] + B[:, None] * np.sin(w)[None, :, None]
    v = q[:, None] + d * R[..., None]
    L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    uv = np.stack(np.broadcast_arrays(w[None] / (2 * np.pi) * us, -L[:, None] * vs), -1)
    i, j = np.meshgrid(np.arange(n - 1), np.arange(sides), indexing="ij")
    k = (i * (sides + 1) + j).ravel()
    s = sides + 1
    f = np.concatenate([np.column_stack([k, k + 1, k + s]), np.column_stack([k + 1, k + s + 1, k + s])])
    c = np.tile([0, phase, 1.0], (n * s, 1))
    g.add(v.reshape(-1, 3), d.reshape(-1, 3), uv.reshape(-1, 2), c, f)


CELL = [(0, 0, .5, .5), (.5, 0, 1, .5), (0, .5, .5, 1), (.5, .5, 1, 1)]


def cards(g, C, N, U, S, cell, phase, dome=0.18, quad=False, rect=None):
    """Leaf cards: centre C, facing N, card-up U, half size S. Four triangles around a raised centre, or a plain quad."""
    k = len(C)
    N = nrm(N)
    U = nrm(U - N * (U * N).sum(1, keepdims=True))
    X = np.cross(U, N)
    S = np.broadcast_to(S, k)
    R = np.array(CELL if rect is None else rect)[cell]
    cor = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]], float)
    v = C[:, None] + (X[:, None] * cor[None, :, :1] + U[:, None] * cor[None, :, 1:]) * S[:, None, None] - N[:, None] * (S * dome)[:, None, None]
    e = 0.004
    u = np.where(cor[None, :, 0] < 0, R[:, 0:1] + e, R[:, 2:3] - e)
    w = np.where(cor[None, :, 1] < 0, R[:, 3:4] - e, R[:, 1:2] + e)
    uv = np.stack([u, w], -1)
    ph = np.repeat(phase, 4)
    if quad:
        f = np.array([[0, 1, 2], [0, 2, 3]])
        m = 4
    else:
        v = np.concatenate([v, (C + N * (S * dome)[:, None])[:, None]], 1)
        uv = np.concatenate([uv, uv.mean(1, keepdims=True)], 1)
        ph = np.repeat(phase, 5)
        f = np.array([[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]])
        m = 5
    F = (f[None] + (np.arange(k) * m)[:, None, None]).reshape(-1, 3)
    vv = v.reshape(-1, 3)
    g.add(vv, np.repeat(N, m, 0), uv.reshape(-1, 2), np.column_stack([np.zeros(len(vv)), ph, np.ones(len(vv))]), F)


def fib(n, rng):
    i = np.arange(n) + 0.5
    y = 1 - 2 * i / n
    a = i * 2.399963 + rng.random() * 6.3
    r = np.sqrt(1 - y * y)
    return np.column_stack([r * np.cos(a), y, r * np.sin(a)])


DIRS = fib(26, np.random.default_rng(1))


def shade(p, lobes, k):
    """Sky light reaching p through the leaf lobes: 1 in the open, dark deep inside or low in the crown."""
    c, r = lobes
    tot, wt = np.zeros(len(p)), 0
    for d in DIRS:
        w = max(0.12, 0.55 + d[1])
        path = np.zeros(len(p))
        for cc, rr in zip(c, r):
            o = (p - cc) / rr
            dd = d / rr
            a, b, q = dd @ dd, o @ dd, (o * o).sum(1) - 1
            s = np.sqrt(np.maximum(b * b - a * q, 0))
            path += np.where(b * b > a * q, np.maximum(0, (-b + s) / a) - np.maximum(0, (-b - s) / a), 0)
        tot += w * np.exp(-k * path)
        wt += w
    return tot / wt


def finish(m, lobes, H, Rm, k_ao, bend, leaf, base=0.0):
    """Wind weight, ambient occlusion and soft crown normals."""
    if m is None:
        return None
    v, c = m["v"], m["c"]
    h = np.clip((v[:, 1] - base) / max(H - base, 1e-3), 0, 1)
    c[:, 0] = np.clip(0.75 * h ** 1.6 + 0.35 * h * np.hypot(v[:, 0], v[:, 2]) / Rm, 0, 1)
    if lobes is not None:
        a = shade(v, lobes, k_ao)
        a = a / np.percentile(a, 97) if leaf else a / max(np.percentile(a, 97), 0.6)
        c[:, 2] *= np.clip(a, 0.12, 1) ** 0.9
        if leaf:
            cc, rr = lobes
            mid = np.average(cc, axis=0, weights=rr.prod(1))
            ext = np.abs(v - mid).max(0) + 1e-3
            q = np.linalg.norm((v[:, None] - cc[None]) / rr[None], axis=2)
            w = np.exp(-4 * q)
            lob = nrm(((v[:, None] - cc[None]) / rr[None] ** 2 * w[..., None]).sum(1))
            out = nrm((v - mid + [0, ext[1] * 0.35, 0]) / ext ** 1.2)
            m["n"] = nrm(m["n"] * (1 - bend) + (lob * 0.6 + out * 0.4) * bend + UP * 0.12)
    return m


def crown(g, lobes, n, size, rng, mix=(0, 1, 3), edge=(2,), edge_p=0.25, under=0.35, quad=False, dome=0.2, tilt=0.4, phases=None, up=0.0, depth=0.80):
    """Cover the lobes with cards facing out, plus some sprays standing out of the surface to break the outline."""
    c, r = lobes
    area = ((r[:, 0] * r[:, 1]) ** 1.6 + (r[:, 0] * r[:, 2]) ** 1.6 + (r[:, 1] * r[:, 2]) ** 1.6) ** (1 / 1.6)
    cnt = np.maximum(4, np.round(n * 1.5 * area / area.sum())).astype(int)
    C, N, U, S, I, PH = [], [], [], [], [], []
    for li, (cc, rr) in enumerate(zip(c, r)):
        d = nrm(fib(cnt[li], rng) + rng.normal(0, 0.10, (cnt[li], 3)))
        p = cc + d * rr * rng.uniform(0.80, 1.0, (len(d), 1))
        o = np.array([np.linalg.norm((p - c2) / r2, axis=1) if j != li else np.full(len(p), 9.0) for j, (c2, r2) in enumerate(zip(c, r))]).min(0)
        keep = (o > depth) & ((d[:, 1] > -0.35) | (rng.random(len(d)) < under))
        p, d = p[keep], d[keep]
        no = nrm(d / rr * rr.mean())
        ed = rng.random(len(p)) < edge_p
        ran = nrm(rng.normal(0, 1, (len(p), 3)))
        nn = np.where(ed[:, None], nrm(np.cross(no, ran)), nrm(no + rng.normal(0, tilt, (len(p), 3)) + UP * 0.1))
        uu = np.where(ed[:, None], no + UP * 0.25, ran + UP * up)
        s = size * rng.uniform(0.78, 1.22, len(p)) * (rr.mean() / r.mean()) ** 0.35
        C.append(p + np.where(ed[:, None], no * s[:, None] * 0.35, 0)); N.append(nn); U.append(uu); S.append(np.where(ed, s * 0.9, s))
        I.append(np.where(ed, rng.choice(edge, len(p)), rng.choice(mix, len(p))))
        PH.append(np.full(len(p), phases[li]) + rng.uniform(-0.04, 0.04, len(p)))
    C, N, U, S, I, PH = (np.concatenate(a) for a in (C, N, U, S, I, PH))
    # flip cards that look inwards, so front faces are what the player sees
    mid = np.average(c, axis=0, weights=r.prod(1))
    fl = ((C - mid) * N).sum(1) < 0
    N[fl] *= -1
    if len(C) > n:
        i = rng.permutation(len(C))[:n]
        C, N, U, S, I, PH = (a[i] for a in (C, N, U, S, I, PH))
    cards(g, C, N, U, S, I, np.clip(PH, 0, 1), dome, quad)


def limbs(g, lobes, phases, trunk, r0, forks, rng, detail, vs, sag=0.0, twigs=4, thin=0.10):
    """Branches from the trunk into each lobe, then smaller ones towards its surface."""
    c, r = lobes
    for i, (cc, rr) in enumerate(zip(c, r)):
        f = np.clip(forks[i], 0, 1)
        k = f * (len(trunk) - 1)
        j = int(k)
        p = trunk[j] + (trunk[min(j + 1, len(trunk) - 1)] - trunk[j]) * (k - j)
        t = nrm(trunk[min(j + 1, len(trunk) - 1)] - trunk[max(j - 1, 0)])
        L = np.linalg.norm(cc - p)
        a = p + t * L * 0.12 + (cc - p) * 0.28 - UP * sag * L * 0.4
        b = p + (cc - p) * 0.66 - UP * sag * L + rng.normal(0, 0.035, 3) * L
        q = curve([p - t * r0 * 0.6, a, b, cc], 7 if detail else 4)
        rad = r0 * (0.62 - 0.22 * f) * np.clip(rr.mean() / r.mean(), 0.7, 1.3)
        tube(g, q, np.linspace(rad, rad * 0.35, len(q)), 6 if detail else 4, phases[i] * 0.999, vs)
        if detail:
            d = nrm(fib(twigs * 2, rng)[:twigs] + rng.normal(0, 0.25, (twigs, 3)) + UP * 0.25)
            for e in d:
                s = q[rng.integers(4, 6)]
                en = cc + e * rr * 0.86
                m = s + (en - s) * 0.5 + rng.normal(0, 0.05, 3) * L + UP * 0.05 * L
                tube(g, curve([s, m, en], 4), np.linspace(rad * 0.45, rad * thin, 4), 3, phases[i] * 0.999, vs)


INFO = {}


def write(name, sp, bark, lods, kind, trunk_r, lobes=None, cut=0.45, rough=0.75, leaves=None):
    g = Glb()
    mats = {}
    if any(b is not None for b, _ in lods):
        bc, bn = bark_texture(bark)
        mats["b"] = g.material("bark", g.texture(bc), g.texture(bn), rough=0.92)
    mats["l"] = g.material("leaves", g.texture(leaves or f"tex/{sp}_leaves.png"), rough=rough, cut=cut, two=True)
    tris = []
    for i, (b, l) in enumerate(lods):
        g.mesh(f"lod{i}", ([(mats["b"], b)] if b is not None else []) + ([(mats["l"], l)] if l is not None else []))
        tris.append(sum(len(m["f"]) for m in (b, l) if m is not None))
    os.makedirs(P, exist_ok=True)
    g.save(f"{P}/{name}.glb")
    v = np.concatenate([m["v"] for m in lods[0] if m is not None])
    lv = lods[0][1]["v"] if lods[0][1] is not None else v
    rad = np.hypot(lv[:, 0], lv[:, 2])
    INFO[name] = dict(file=f"plants/{name}.glb", kind=kind, species=sp, height=round(float(v[:, 1].max()), 2),
                      crown_radius=round(float(np.percentile(rad, 97)), 2), crown_base=round(float(max(0, np.percentile(lv[:, 1], 3))), 2),
                      trunk_radius=round(float(trunk_r), 3), triangles=tris)
    print(name, INFO[name]["height"], INFO[name]["crown_radius"], tris, flush=True)


def tree(name, sp, bark, lobes, trunk, r0, forks, rng, n0, size, n1=230, vs=0.5, us=2, flare=0.5, k_ao=0.35, bend=0.72, twigs=4, sag=0.0, stems=None, top=0.55, kind="tree", **kw):
    """The common tree: trunk, limbs into leaf lobes, cards over the lobes."""
    c, r = lobes
    ph = np.random.default_rng(zlib.crc32(name.encode())).random(len(c)) * 0.92 + 0.04
    H = float((c[:, 1] + r[:, 1]).max())
    Rm = float((np.hypot(c[:, 0], c[:, 2]) + r[:, 0]).max())
    lods = []
    for d in (1, 0):
        b, l = Geo(), Geo()
        rr = np.random.default_rng(zlib.crc32(name.encode()) + 5)
        for q in [trunk] + (stems or []):
            q2 = curve(q, 11 if d else 5)
            tube(b, q2, r0 * np.linspace(1, top, len(q2)) ** 0.8, 10 if d else 6, 0, vs, us, flare if d else 0)
        limbs(b, lobes, ph, curve(trunk, 24), r0, forks, rr, d, vs, sag, twigs)
        crown(l, lobes, n0 if d else n1, size if d else size * 1.42 * (n0 / 1000 / (n1 / 260)) ** 0.25, rr, quad=not d, phases=ph, **kw)
        lods.append((finish(b.get(), lobes, H, Rm, k_ao * 0.6, 0, False), finish(l.get(), lobes, H, Rm, k_ao, bend, True)))
    write(name, sp, bark, lods, kind, r0)


def spread(n, rng, rx, ry, y0, lobe, flat=1.0, jit=0.1, lo=-0.35, hi=1.0, core=True):
    """Lobes over a dome: n around the outside plus a big core."""
    d = fib(int(n * 2 / (hi - lo) + 0.5), rng)
    d = d[(d[:, 1] >= lo) & (d[:, 1] <= hi)]
    c = d * [rx, ry, rx] * rng.uniform(1 - jit, 1 + jit, (len(d), 1)) + [0, y0, 0]
    r = lobe * rng.uniform(0.82, 1.2, (len(d), 1)) * [1, flat, 1]
    if core:
        c, r = np.vstack([c, [0, y0, 0]]), np.vstack([r, [rx * 0.8, ry * 0.75, rx * 0.8]])
    return c, r


def forks_by_height(c, trunk, lo, hi):
    y = np.asarray(trunk)[:, 1]
    f = (c[:, 1] - np.ptp(c[:, 1]) * 0.6 - y[0]) / (y[-1] - y[0])
    return np.clip(f, lo, hi)


# ---------- species ----------
def pine(v):
    r = np.random.default_rng(40 + v)
    H, R = [(11.0, 5.0), (13.5, 5.8), (8.5, 4.2)][v]
    lean = r.normal(0, 0.5, 2)
    top = np.array([lean[0], H * 0.70, lean[1]])
    trunk = [[0, -0.3, 0], [lean[0] * -0.35, H * 0.25, lean[1] * 0.4], [lean[0] * 0.5, H * 0.48, lean[1] * 0.2], top]
    n = [13, 16, 11][v]
    i = np.arange(n) + 0.5
    q, a = np.sqrt(i / n), i * 2.39996 + r.random() * 6
    c = np.column_stack([q * np.cos(a) * R * 0.76, H * 0.90 - (q ** 2) * H * 0.11 + r.normal(0, 0.12, n), q * np.sin(a) * R * 0.76]) + [top[0], 0, top[2]]
    rr = np.column_stack([np.full(n, R * 0.33), np.full(n, R * 0.17), np.full(n, R * 0.33)]) * r.uniform(0.85, 1.2, (n, 1))
    tree(f"pine_{'abc'[v]}", "pine", "pine", (c, rr), trunk, [0.30, 0.36, 0.24][v], r.uniform(0.74, 0.99, n), r, [760, 900, 620][v], R * 0.145, vs=0.4,
         k_ao=0.30, under=0.18, sag=0.03, tilt=0.35, edge_p=0.22, dome=0.25, twigs=5)


def cypress(v):
    r = np.random.default_rng(60 + v)
    H, R = [(11.0, 0.95), (13.5, 1.05), (8.0, 0.80)][v]
    n = 13
    y = np.linspace(0.09, 0.93, n)
    w = np.sin(np.pi * np.clip(y * 0.86 + 0.13, 0, 1)) ** 0.75
    a = np.arange(n) * 2.4 + r.random() * 6
    c = np.column_stack([np.cos(a) * 0.16 * R * w, y * H, np.sin(a) * 0.16 * R * w])
    rr = np.column_stack([R * w * 0.9, np.full(n, H * 0.095), R * w * 0.9]) * r.uniform(0.92, 1.08, (n, 1))
    trunk = [[0, -0.3, 0], [0, H * 0.3, 0], [0, H * 0.6, 0], [0, H * 0.9, 0]]
    tree(f"cypress_{'abc'[v]}", "cypress", "smooth", (c, rr), trunk, 0.17, y * 0.9, r, [620, 760, 480][v], 0.50, vs=0.6, k_ao=0.55, bend=0.8, twigs=0, flare=0.3,
         top=0.1, under=1.0, up=5.0, edge=(0, 1, 2), mix=(0, 1, 2), edge_p=0.30, tilt=0.28, dome=0.12, depth=0.86)


def olive(v):
    r = np.random.default_rng(80 + v)
    H, R = [(5.2, 2.7), (6.0, 3.1), (4.3, 2.3)][v]
    s = r.uniform(-0.4, 0.4, 2)
    trunk = [[0, -0.2, 0], [s[0] * 0.5, H * 0.10, s[1] * 0.3], [-s[0] * 0.2, H * 0.22, s[1] * 0.5], [s[0] * 1.2, H * 0.42, -s[1] * 0.5]]
    st = [[[0.03, -0.1, 0.03], [-s[0] * 0.2, H * 0.14, s[1] * 0.4], [-0.45, H * 0.30, 0.25], [-R * 0.34, H * 0.52, R * 0.22]]]
    c, rr = spread([11, 13, 9][v], r, R * 0.68, H * 0.25, H * 0.66, R * 0.40, 0.80, 0.2, lo=-0.5, core=False)
    tree(f"olive_{'abc'[v]}", "olive", "olive", (c, rr), trunk, [0.30, 0.36, 0.25][v], forks_by_height(c, trunk, 0.6, 0.98), r, [620, 720, 520][v], R * 0.19, vs=0.7,
         flare=0.9, stems=st, k_ao=0.42, under=0.4, edge_p=0.34, tilt=0.5, top=0.7)


def oak(v):
    r = np.random.default_rng(100 + v)
    H, R = [(9.5, 4.9), (11.5, 5.6), (7.5, 4.0)][v]
    s = r.uniform(-0.4, 0.4, 2)
    trunk = [[0, -0.3, 0], [s[0] * 0.5, H * 0.15, 0], [s[0], H * 0.32, s[1]], [0, H * 0.58, 0]]
    c, rr = spread([17, 20, 14][v], r, R * 0.68, H * 0.29, H * 0.60, R * 0.36, 0.82, 0.14, lo=-0.6)
    tree(f"oak_{'abc'[v]}", "oak", "oak", (c, rr), trunk, [0.36, 0.44, 0.29][v], forks_by_height(c, trunk, 0.5, 0.98), r, [840, 960, 740][v], R * 0.150, vs=0.45,
         k_ao=0.42, under=0.5, edge_p=0.25)


def citrus(v):
    r = np.random.default_rng(120 + v)
    H, R = [(3.7, 1.65), (3.2, 1.45)][v]
    trunk = [[0, -0.1, 0], [0.04, H * 0.14, 0], [0, H * 0.27, 0.03], [0, H * 0.5, 0]]
    c, rr = spread(11, r, R * 0.60, H * 0.27, H * 0.58, R * 0.42, 0.9, 0.12, lo=-0.7)
    tree(f"citrus_{'ab'[v]}", "citrus", "smooth", (c, rr), trunk, 0.10, forks_by_height(c, trunk, 0.5, 0.98), r, 520, R * 0.215, vs=1.2, k_ao=0.9, under=0.7,
         mix=(0, 1, 1, 3), edge_p=0.18)


def jacaranda(v):
    r = np.random.default_rng(140 + v)
    H, R = [(8.5, 4.9), (10.0, 5.6), (7.0, 4.1)][v]
    s = r.uniform(-0.5, 0.5, 2)
    trunk = [[0, -0.3, 0], [s[0] * 0.4, H * 0.16, s[1] * 0.2], [s[0], H * 0.30, s[1]], [s[0] * 0.5, H * 0.52, 0]]
    c, rr = spread([16, 19, 13][v], r, R * 0.72, H * 0.24, H * 0.68, R * 0.31, 0.72, 0.18, lo=-0.4, core=False)
    tree(f"jacaranda_{'abc'[v]}", "jacaranda", "smooth", (c, rr), trunk, [0.27, 0.32, 0.22][v], forks_by_height(c, trunk, 0.55, 0.98), r, [760, 800, 660][v], R * 0.140, vs=0.6,
         k_ao=0.30, under=0.4, edge_p=0.22, edge=(2, 2, 2, 3), tilt=0.28, bend=0.8, twigs=5)


def oleander(v):
    r = np.random.default_rng(160 + v)
    H, R = [(3.4, 1.7), (2.6, 1.5)][v]
    trunk = [[0, -0.1, 0], [0.1, H * 0.2, 0], [0.16, H * 0.4, 0.1], [0.1, H * 0.6, 0.1]]
    st = [[[0.05, -0.1, 0.05], [np.cos(a) * 0.3, H * 0.25, np.sin(a) * 0.3], [np.cos(a) * 0.6, H * 0.5, np.sin(a) * 0.6]] for a in (1.2, 3.1, 4.9)]
    c, rr = spread(11, r, R * 0.62, H * 0.28, H * 0.58, R * 0.42, 0.95, 0.15, lo=-0.7)
    tree(f"oleander_{'ab'[v]}", "oleander", "smooth", (c, rr), trunk, 0.05, forks_by_height(c, trunk, 0.4, 0.98), r, 480, R * 0.225, vs=1.5, k_ao=0.8, under=0.7, stems=st,
         flare=0.2, edge_p=0.28, mix=(0, 1, 1, 0, 3))


def blossom(v):
    r = np.random.default_rng(180 + v)
    H, R = [(5.2, 2.8), (4.4, 2.4), (6.0, 3.2)][v]
    s = r.uniform(-0.3, 0.3, 2)
    trunk = [[0, -0.2, 0], [s[0] * 0.4, H * 0.14, s[1]], [s[0], H * 0.28, 0], [0, H * 0.52, 0]]
    c, rr = spread([14, 12, 16][v], r, R * 0.68, H * 0.27, H * 0.64, R * 0.35, 0.82, 0.18, lo=-0.45, core=False)
    tree(f"blossom_{'abc'[v]}", "blossom", "cherry", (c, rr), trunk, [0.15, 0.13, 0.18][v], forks_by_height(c, trunk, 0.5, 0.98), r, [660, 560, 760][v], R * 0.165, vs=0.9,
         k_ao=0.36, under=0.45, edge_p=0.16, tilt=0.24, bend=0.85, twigs=5)


def fronds(g, top, n, L, rng, el, droop, rows, half, phase0=0.0, w=0.25, seg=6):
    """Feather palm crown: arched V-section strips, one atlas row each."""
    for i in range(n):
        a = i * 2.39996 + rng.normal(0, 0.12)
        e = np.radians(el[0] + (el[1] - el[0]) * (i / max(n - 1, 1)) + rng.normal(0, 4))
        l = L * rng.uniform(0.88, 1.08)
        t = np.linspace(0, 1, seg + 1)
        ang = e - np.radians(droop) * t ** 1.4 * (0.75 + 0.35 * np.cos(e))
        dl = l / seg
        x = np.concatenate([[0], np.cumsum(np.cos((ang[1:] + ang[:-1]) / 2) * dl)])
        y = np.concatenate([[0], np.cumsum(np.sin((ang[1:] + ang[:-1]) / 2) * dl)])
        o = np.array([np.cos(a), 0, np.sin(a)])
        q = top + o * (x[:, None] + 0.10) + UP * y[:, None]
        S = np.array([-np.sin(a), 0, np.cos(a)])
        T = np.gradient(q, axis=0)
        N = nrm(np.cross(S, T))
        N *= np.sign(N[:, 1:2].mean()) or 1
        tw = rng.normal(0, 0.25)
        S2 = nrm(S * np.cos(tw * t)[:, None] + N * np.sin(tw * t)[:, None])
        hw = l * w
        vee = 0.34 * (1 - 0.7 * t)[:, None]
        r = rows[rng.integers(len(rows))]
        V = np.stack([q - S2 * hw + N * hw * vee, q, q + S2 * hw + N * hw * vee], 1).reshape(-1, 3)
        uv = np.stack([np.repeat(t * 0.994 + 0.003, 3), np.tile([(r + 0.012) / 4, (r + 0.5) / 4, (r + 0.988) / 4], seg + 1)], 1)
        k = np.arange(seg)[:, None] * 3 + np.array([0, 1])
        k = k.ravel()
        f = np.concatenate([np.column_stack([k, k + 3, k + 1]), np.column_stack([k + 1, k + 3, k + 4])])
        if ((np.cross(V[f[0, 1]] - V[f[0, 0]], V[f[0, 2]] - V[f[0, 0]])) @ N[0]) < 0:
            f = f[:, ::-1]
        ao = np.clip(0.35 + 0.65 * t + 0.25 * np.sin(e), 0.2, 1) * (0.62 if e < -0.2 else 1)
        nn = nrm(N * 0.65 + o * 0.35 + UP * 0.25)
        g.add(V, np.repeat(nn, 3, 0), uv, np.column_stack([np.repeat(0.35 + 0.65 * t ** 1.5, 3), np.full(len(V), rng.random()), np.repeat(ao, 3)]), f)


def ringed(g, q, r, sides, vs, us, boots):
    tube(g, q, r, sides, 0, vs, us, 0.35)
    if boots:
        v, n, uv, c, f = g.p[-1]
        k = np.arange(len(v))
        v += n * (0.035 * np.where((k // (sides + 1) + k % (sides + 1)) % 2 == 0, 1, -0.4))[:, None]


def sway_trunk(g, H):
    for v, n, uv, c, f in g.p:
        c[:, 0] = np.clip(v[:, 1] / H, 0, 1) ** 2 * 0.35


def datepalm(v):
    r = np.random.default_rng(200 + v)
    H = [8.5, 11.0, 6.0][v]
    s = [0.4, -0.9, 0.2][v]
    q0 = [[0, -0.2, 0], [s * 0.15, H * 0.3, 0], [s * 0.45, H * 0.65, s * 0.1], [s, H, s * 0.2]]
    lods = []
    for d in (1, 0):
        r2 = np.random.default_rng(210 + v)
        b, l = Geo(), Geo()
        q = curve(q0, 26 if d else 6)
        R = np.interp(np.linspace(0, 1, len(q)), [0, 0.06, 0.8, 0.95, 1], [0.27, 0.21, 0.19, 0.27, 0.17])
        ringed(b, q, R, 9 if d else 5, 0.9, 2, d)
        top = q[-1] + UP * 0.05
        fronds(l, top, 42 if d else 20, 3.5, r2, (82, -28), 78, (0, 1, 2), 0, seg=7 if d else 4, w=0.17 if d else 0.21)
        fronds(l, top - UP * 0.25, 9 if d else 5, 2.6, r2, (-38, -66), 32, (3,), 0, seg=4 if d else 2, w=0.16)
        sway_trunk(b, H)
        for vv, n, uv, c, f in l.p:
            c[:, 0] = 0.35 + 0.65 * (c[:, 0] - 0.35) / 0.65
        lods.append((b.get(), l.get()))
    write(f"datepalm_{'abc'[v]}", "palm", "palm", lods, "palm", 0.21)


def fanpalm(v):
    r = np.random.default_rng(220 + v)
    H = [7.5, 2.0][v]
    stems = [[[0, -0.2, 0], [0.15, H * 0.35, 0], [0.1, H * 0.7, 0.1], [0.3, H, 0.1]]]
    if v:
        stems = [[[x * 0.3, -0.1, z * 0.3], [x * 0.5, h * 0.5, z * 0.5], [x, h, z]] for x, z, h in ((0, 0, 1.9), (0.75, 0.2, 1.2), (-0.5, 0.65, 0.9), (-0.3, -0.7, 0.55))]
    lods = []
    for d in (1, 0):
        r2 = np.random.default_rng(230 + v)
        b, l = Geo(), Geo()
        for q0 in stems:
            q = curve(q0, 14 if d else 5)
            tube(b, q, np.linspace(0.20, 0.15, len(q)) * (0.7 if v else 1), 9 if d else 5, 0, 0.8, 2, 0.4)
            top = q[-1]
            n = (40 if d else 18) if not v else (22 if d else 9)
            sz = 0.80 if not v else 0.52
            for i in range(n):
                f = i / (n - 1)
                a = i * 2.39996 + r2.normal(0, 0.1)
                e = np.radians(80 - 112 * f + r2.normal(0, 5))
                dead = f > 0.90 and not v
                o = np.array([np.cos(a) * np.cos(e), np.sin(e), np.sin(a) * np.cos(e)])
                s = sz * r2.uniform(0.85, 1.1) * (1 if d else 1.25)
                L = sz * 0.86
                U = nrm(o - UP * 0.35 * np.cos(e))
                N = nrm(np.cross(np.cross(U, UP + o * 0.01), U) + r2.normal(0, 0.12, 3))
                C = top + o * L + U * s * 0.35
                # leaf blade folded along its middle, tips drooping
                X = np.cross(U, N)
                R0 = CELL[3 if dead else r2.integers(3)]
                k = 3
                V, uv = [], []
                for y in np.linspace(-1, 1, k + 1 if d else 2):
                    for x in (-1, 0, 1):
                        z = 0.22 * abs(x) - 0.22 * max(0, y + 0.2) ** 2 - 0.10 * abs(x) * (y > 0)
                        V.append(C + X * x * s + U * y * s + N * z * s)
                        uv.append([(R0[0] + R0[2]) / 2 + x * 0.246, (R0[1] + R0[3]) / 2 - y * 0.246])
                V = np.array(V)
                m = len(V) // 3 - 1
                F = np.array([[j * 3 + h, j * 3 + h + 1, j * 3 + h + 3, j * 3 + h + 1, j * 3 + h + 4, j * 3 + h + 3] for j in range(m) for h in (0, 1)]).reshape(-1, 3)
                if np.cross(V[F[0, 1]] - V[F[0, 0]], V[F[0, 2]] - V[F[0, 0]]) @ N < 0:
                    F = F[:, ::-1]
                t = np.repeat(np.linspace(0, 1, m + 1), 3)
                ao = np.clip(0.45 + 0.4 * t + 0.35 * np.sin(e), 0.2, 1)
                l.add(V, nrm(np.tile(N * 0.6 + o * 0.45 + UP * 0.2, (len(V), 1))), np.array(uv), np.column_stack([0.35 + 0.65 * t, np.full(len(V), r2.random()), ao]), F)
        sway_trunk(b, H)
        lods.append((b.get(), l.get()))
    write(f"fanpalm_{'ab'[v]}", "fanpalm", "fanpalm", lods, "palm" if not v else "shrub", 0.17 if not v else 0.12)


def mound(name, sp, lobes, n0, n1, size, seed, kind="shrub", bend=0.72, k_ao=1.2, solid=0.0, **kw):
    """Shrub: leaf lobes sitting on the ground, no visible stem."""
    c, r = lobes
    ph = np.random.default_rng(seed).random(len(c))
    H, Rm = float((c[:, 1] + r[:, 1]).max()), float((np.hypot(c[:, 0], c[:, 2]) + r[:, 0]).max())
    lods = []
    for d in (1, 0):
        l, rng = Geo(), np.random.default_rng(seed + 1)
        crown(l, lobes, n0 if d else n1, size if d else size * 1.45, rng, quad=not d, phases=ph, **kw)
        for v, *_ in l.p:
            v[:, 1] = np.maximum(v[:, 1], -0.05)
        lods.append((None, finish(l.get(), lobes, H, Rm, k_ao, bend, True)))
    write(name, sp, None, lods, kind, 0)


def heap(n, rng, rx, h, lobe, flat=0.9):
    i = np.arange(n) + 0.5
    q, a = np.sqrt(i / n), i * 2.39996 + rng.random() * 6
    c = np.column_stack([q * np.cos(a) * rx, h * (1 - 0.65 * q ** 2) * rng.uniform(0.8, 1.1, n) - lobe * flat * 0.8, q * np.sin(a) * rx])
    return c + [0, lobe * 0.15, 0], np.tile([lobe, lobe * flat, lobe], (n, 1)) * rng.uniform(0.85, 1.2, (n, 1))


def shrubs():
    R = np.random.default_rng
    mound("bougainvillea_a", "bougainvillea", heap(9, R(1), 1.35, 1.7, 0.85), 330, 90, 0.42, 1, k_ao=0.9, mix=(0, 1, 0, 1, 0, 1, 3), under=0.3, edge_p=0.12, tilt=0.26, bend=0.82)
    mound("bougainvillea_b", "bougainvillea", heap(13, R(2), 2.3, 1.45, 0.85), 460, 120, 0.44, 2, k_ao=0.9, mix=(0, 1, 0, 1, 0, 1, 3), under=0.3, edge_p=0.12, tilt=0.26, bend=0.82)
    mound("bush_a", "bush", heap(8, R(3), 0.95, 1.25, 0.66), 260, 70, 0.32, 3, k_ao=1.1, edge_p=0.25)
    mound("bush_b", "bush", heap(11, R(4), 1.5, 1.0, 0.65), 330, 85, 0.33, 4, k_ao=1.1, edge_p=0.25)
    mound("rosemary_a", "rosemary", heap(9, R(5), 0.75, 0.85, 0.42), 230, 60, 0.27, 5, k_ao=1.5, edge_p=0.4, edge=(2, 3), up=1.0)
    mound("hedge_ball", "boxwood", (np.array([[0, 0.55, 0]]), np.array([[0.60, 0.58, 0.60]])), 210, 60, 0.24, 6, k_ao=0.9, edge_p=0.0, tilt=0.22, under=1, bend=0.85)
    x = np.linspace(-0.85, 0.85, 4)
    mound("hedge_a", "boxwood", (np.column_stack([np.repeat(x, 2), np.tile([0.34, 0.74], 4), np.zeros(8)]), np.tile([0.40, 0.36, 0.38], (8, 1))), 330, 90, 0.23, 7, k_ao=0.9, edge_p=0.0, tilt=0.2, under=1, bend=0.8)
    mound("flowerbed_a", "flowers", heap(12, R(8), 0.85, 0.52, 0.32, 0.8), 210, 60, 0.24, 8, k_ao=1.6, mix=(0, 1, 2, 3), edge=(0, 1, 3), edge_p=0.08, up=0)
    mound("flowerbed_b", "flowers", heap(12, R(9), 0.95, 0.48, 0.32, 0.8), 210, 60, 0.24, 9, k_ao=1.6, mix=(0, 0, 2), edge=(0,), edge_p=0.08)


def fans(name, sp, items, seed, k_ao=0.0, kind="shrub", H=1.0):
    """Clumps of upright cards. items: (count, count lod1, cells, half size, ring radius, lean range, root height)."""
    lods = []
    for d in (1, 0):
        l, r = Geo(), np.random.default_rng(seed)
        for n, n1, cells_, s, rad, lean, y in items:
            k = n if d else n1
            i = np.arange(k) + 0.5
            q, a = np.sqrt(i / k), i * 2.39996 + r.random() * 6
            o = np.column_stack([np.cos(a), np.zeros(k), np.sin(a)])
            th = np.radians(lean[0] + (lean[1] - lean[0]) * q + r.normal(0, 4, k))[:, None]
            U = UP * np.cos(th) + o * np.sin(th)
            tw = r.uniform(-0.9, 0.9, k)[:, None]
            side = np.cross(U, o + 1e-3)
            N = nrm(np.cross(side * np.cos(tw) + nrm(np.cross(U, side)) * np.sin(tw), U))
            N *= np.where((N * o).sum(1, keepdims=True) < 0, -1, 1)
            S = s * r.uniform(0.85, 1.12, k) * (1 if d else 1.15)
            C = o * (rad * q)[:, None] + UP * y + U * S[:, None] * 0.97
            g0 = l.k
            cards(l, C, N, U, S, r.choice(cells_, k), r.random(k), 0.10, quad=not d)
        m = l.get()
        v = m["v"]
        h = np.clip(v[:, 1] / H, 0, 1)
        m["c"][:, 0] = h ** 1.3
        m["c"][:, 2] = np.clip(0.38 + 0.75 * h, 0, 1)
        m["n"] = nrm(m["n"] * 0.25 + nrm(v * [1, 0, 1] + UP * 0.01) * 0.35 + UP * 0.75)
        v[:, 1] = np.maximum(v[:, 1], -0.04)
        lods.append((None, m))
    write(name, sp, None, lods, kind, 0)


def clumps():
    fans("lavender_a", "lavender", [(34, 12, [0, 1], 0.42, 0.22, (4, 52), 0.02), (18, 8, [3], 0.27, 0.22, (15, 75), 0.0)], 21, H=0.85)
    fans("lavender_b", "lavender", [(46, 15, [0, 1], 0.46, 0.40, (4, 48), 0.02), (24, 9, [3], 0.30, 0.38, (15, 75), 0.0)], 22, H=0.9)
    fans("drygrass_a", "grasses", [(26, 9, [0, 1], 0.52, 0.16, (3, 46), 0.0)], 23, H=1.0, kind="grass")
    fans("drygrass_b", "grasses", [(20, 7, [1, 1, 0], 0.36, 0.14, (3, 55), 0.0)], 24, H=0.7, kind="grass")
    fans("reeds_a", "grasses", [(34, 11, [2, 3], 1.05, 0.65, (2, 17), 0.0)], 25, H=2.0, kind="grass")
    fans("reeds_b", "grasses", [(24, 8, [2, 3], 0.85, 0.45, (2, 20), 0.0)], 26, H=1.7, kind="grass")


def paint_solid():
    """Small painted sheet for the succulents, grass blades: agave left, cactus pad centre, blades right."""
    n = 512
    y, x = np.mgrid[0:n, 0:n] / n
    r = np.random.default_rng(3)
    im = np.zeros((n, n, 3), np.float32)
    H = lambda h: lin(np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)]) / 255)
    f = fnoise(n, 2.2, 5)[..., None]
    # agave leaf: u across 0..0.25, v root (bottom) to tip (top)
    u = np.abs(x / 0.25 * 2 - 1)[..., None]
    t = (1 - y)[..., None]
    a = H("6f9a8c") * (1 - t) + H("9cc0a8") * t
    a = a * (0.85 + 0.3 * f) + (H("e6d58f") - a) * np.clip((u - 0.74) * 9, 0, 1) * 0.85
    a = a + (H("5a3420") - a) * np.clip((t - 0.955) * 40, 0, 1)
    im = np.where((x < 0.25)[..., None], a, im)
    # cactus pad with spine dots
    c = (H("5f8f3f") * (1 - t) + H("9abf58") * t) * (0.85 + 0.3 * f)
    px, py = (x - 0.25) * 22, y * 22
    px = px + 0.5 * (np.floor(py) % 2)
    dd = np.hypot(px % 1 - 0.5, py % 1 - 0.5)[..., None]
    c = c + (H("f1e6bd") - c) * np.clip((0.17 - dd) * 14, 0, 1)
    c = c * (1 - 0.18 * np.clip(1 - np.abs(dd - 0.22) * 9, 0, 1))
    c = np.where((y > 0.875)[..., None], H("c9304a") * (0.8 + 0.4 * f), c)
    im = np.where(((x >= 0.25) & (x < 0.625))[..., None], c, im)
    # grass blades: 4 hues, root dark to tip light
    k = np.clip(((x - 0.625) / 0.375 * 4).astype(int), 0, 3)
    lo = np.array([H("3f6e1c"), H("4a7d22"), H("3a6a20"), H("6f7d30")])[k]
    hi = np.array([H("8cc63f"), H("a5d255"), H("7ab83a"), H("cfc46e")])[k]
    im = np.where((x >= 0.625)[..., None], lo * (1 - t) ** 1.2 + hi * (1 - (1 - t) ** 1.2), im)
    save(f"{P}/tex/solid.png", srgb(im))
    return "tex/solid.png"


def blade_strip(g, q, S, w, u, phase, N, sag=0.0, thick=None, v0=0.0, ao=(0.45, 1)):
    n = len(q)
    t = np.linspace(0, 1, n)
    W = (np.asarray(w)[:, None] * S)
    if thick is None:
        V = np.stack([q - W, q + W], 1).reshape(-1, 3)
        uv = np.stack([np.tile([u[0], u[1]], n), 1 - np.repeat(t, 2) * 0.98 - 0.01], 1)
        k = np.arange(n - 1) * 2
        f = np.concatenate([np.column_stack([k, k + 1, k + 2]), np.column_stack([k + 1, k + 3, k + 2])])
        nn, m = np.repeat(N, 2, 0), 2
    else:
        D = thick[:, None] * N
        V = np.stack([q - W + D * 0.2, q - D, q + W + D * 0.2, q + D * 0.35], 1).reshape(-1, 3)
        um = (u[0] + u[1]) / 2
        uv = np.stack([np.tile([u[0], um, u[1], um], n), 1 - np.repeat(t, 4) * 0.98 - 0.01], 1)
        f = []
        for i in range(n - 1):
            for a in range(4):
                b = (a + 1) % 4
                f += [[i * 4 + a, i * 4 + b, i * 4 + a + 4], [i * 4 + b, i * 4 + b + 4, i * 4 + a + 4]]
        f = np.array(f)
        c = np.repeat(q, 4, 0)
        nn, m = nrm(V - c + 1e-6), 4
    fn = np.cross(V[f[:, 1]] - V[f[:, 0]], V[f[:, 2]] - V[f[:, 0]])
    if (fn * nn[f[:, 0]]).sum() < 0:
        f = f[:, ::-1]
    g.add(V, nn, uv, np.column_stack([np.repeat(t ** 1.4, m), np.full(len(V), phase), np.repeat(ao[0] + (ao[1] - ao[0]) * t, m)]), f)


def solids():
    tex = paint_solid()
    for v, (n, L) in enumerate(((30, 1.05), (24, 0.75))):
        lods = []
        for d in (1, 0):
            g, r = Geo(), np.random.default_rng(30 + v)
            k = n if d else 16
            for i in range(k):
                a, e = i * 2.39996, np.radians(80 - 68 * (i / k) ** 0.8 + r.normal(0, 3))
                o = np.array([np.cos(a), 0, np.sin(a)])
                l = L * r.uniform(0.85, 1.08) * (0.72 + 0.28 * i / k)
                s = 5 if d else 3
                t = np.linspace(0, 1, s)
                an = e + np.radians(14) * np.sin(t * 3) - np.radians(16) * t ** 2
                q = o * (np.cos(an) * l * t)[:, None] + UP * (np.sin(an) * l * t + 0.05)[:, None] + o * 0.06
                S = np.array([-np.sin(a), 0, np.cos(a)])
                w = l * 0.115 * np.interp(t, [0, 0.35, 0.75, 1], [0.75, 1.0, 0.62, 0.03])
                N = nrm(np.cross(S, np.gradient(q, axis=0)))
                N *= np.sign(N[:, 1].mean())
                blade_strip(g, q, S, w, (0.005, 0.245), r.random(), N, thick=w * 0.42, ao=(0.35, 1))
            m = g.get()
            m["c"][:, 0] *= 0.15
            m["n"] = nrm(m["n"] + UP * 0.25)
            lods.append((None, m))
        write(f"agave_{'ab'[v]}", "agave", None, lods, "shrub", 0, leaves=tex, rough=0.6)
    for v in range(2):
        r = np.random.default_rng(70 + v)
        pads = []

        def grow(p, up, face, s, depth):
            pads.append((p + up * s, up, face, s, depth))
            if depth >= (4 if v == 0 else 3):
                return
            for j in range(r.integers(1, 4) if depth else 3):
                a = r.uniform(-1.05, 1.05)
                x = np.cross(up, face)
                u2 = nrm(up * np.cos(a) + x * np.sin(a) + face * r.normal(0, 0.25) + UP * 0.25)
                f2 = nrm(face + x * r.normal(0, 0.7))
                f2 = nrm(f2 - u2 * (f2 @ u2))
                grow(p + up * s * (1 + 0.92 * np.cos(a)) + x * np.sin(a) * s * 0.62, u2, f2, s * r.uniform(0.74, 0.95), depth + 1)
        for a in ((0.3, 2.6, 4.4) if v == 0 else (1.0, 3.6)):
            o = np.array([np.cos(a), 0, np.sin(a)])
            grow(o * 0.12, nrm(UP + o * 0.45), nrm(np.cross(UP + o * 0.45, o) * r.choice([-1, 1]) + o * 0.3), 0.20, 0)
        pads = [p for p in pads if p[0][1] > 0.05][:46]
        lods = []
        for d in (1, 0):
            g = Geo()
            nu, nv = (8, 4) if d else (4, 2)
            for i, (c, up, face, s, dep) in enumerate(pads):
                x = np.cross(up, face)
                th = np.linspace(0, np.pi, nv + 1)
                ph = np.linspace(0, 2 * np.pi, nu + 1)
                T, F = np.meshgrid(th, ph, indexing="ij")
                wy = -np.cos(T)
                wx = np.sin(T) * np.cos(F) * (0.62 + 0.10 * wy)
                wz = np.sin(T) * np.sin(F) * 0.17
                V = c + (x * wx[..., None] + up * wy[..., None] + face * wz[..., None]) * s
                N = nrm(x * (wx / 0.45)[..., None] + up * wy[..., None] + face * (wz / 0.05)[..., None])
                uv = np.stack([0.4375 + wx * 0.26, 0.45 - wy * 0.40], -1)
                j, k = np.meshgrid(np.arange(nv), np.arange(nu), indexing="ij")
                q = (j * (nu + 1) + k).ravel()
                f = np.concatenate([np.column_stack([q, q + 1, q + nu + 1]), np.column_stack([q + 1, q + nu + 2, q + nu + 1])])
                fn = np.cross(V.reshape(-1, 3)[f[:, 1]] - V.reshape(-1, 3)[f[:, 0]], V.reshape(-1, 3)[f[:, 2]] - V.reshape(-1, 3)[f[:, 0]])
                if (fn * N.reshape(-1, 3)[f[:, 0]]).sum() < 0:
                    f = f[:, ::-1]
                H = np.clip(V[..., 1] / 1.6, 0, 1).ravel()
                g.add(V.reshape(-1, 3), N.reshape(-1, 3), uv.reshape(-1, 2), np.column_stack([H * 0.2, np.full(H.size, r.random()), 0.5 + 0.5 * np.clip(H * 2, 0, 1)]), f)
                if d and dep >= 2:
                    for a in np.linspace(-0.7, 0.7, r.integers(0, 4)):
                        p = c + up * s * np.cos(a) + x * s * 0.62 * np.sin(a)
                        u2 = nrm(up * np.cos(a) + x * np.sin(a))
                        w = nrm(np.cross(u2, face))
                        ring = np.array([w, face, -w, -face]) * 0.022
                        V2 = np.vstack([p + ring, p + ring * 1.15 + u2 * 0.045, [p + u2 * 0.065]])
                        F2 = np.array([[a_, (a_ + 1) % 4, a_ + 4] for a_ in range(4)] + [[(a_ + 1) % 4, (a_ + 1) % 4 + 4, a_ + 4] for a_ in range(4)] + [[a_ + 4, (a_ + 1) % 4 + 4, 8] for a_ in range(4)])
                        N2 = nrm(V2 - p - u2 * 0.01)
                        if (np.cross(V2[F2[0, 1]] - V2[F2[0, 0]], V2[F2[0, 2]] - V2[F2[0, 0]]) @ N2[0]) < 0:
                            F2 = F2[:, ::-1]
                        g.add(V2, N2, np.tile([0.44, 0.94], (9, 1)), np.tile([0.15, 0.5, 1.0], (9, 1)), F2)
            lods.append((None, g.get()))
        write(f"pricklypear_{'ab'[v]}", "pricklypear", None, lods, "shrub", 0, leaves=tex, rough=0.7)
    for v, (n, h, sp) in enumerate(((15, 0.17, 0.09), (11, 0.24, 0.11))):
        lods = []
        for d in (1, 0):
            g, r = Geo(), np.random.default_rng(50 + v)
            for i in range(n if d else 6):
                a = r.random() * 6.3
                o = np.array([np.cos(a), 0, np.sin(a)])
                p = np.array([r.normal(0, sp), 0, r.normal(0, sp)])
                l = h * r.uniform(0.65, 1.2)
                s = 4 if d else 2
                t = np.linspace(0, 1, s)
                b = r.uniform(0.25, 0.75)
                q = p + UP * (l * t * (1 - 0.25 * b * t))[:, None] + o * (l * b * t ** 2)[:, None] - UP * 0.01
                S = nrm(np.array([-np.sin(a), 0, np.cos(a)]) + r.normal(0, 0.4, 3) * [1, 0, 1])
                w = 0.0052 * r.uniform(0.8, 1.3) * np.interp(t, [0, 0.4, 1], [0.8, 1, 0.08]) * (1 if d else 2.0)
                k = 0.625 + 0.375 * r.choice([0, 1, 2, 3], p=[0.36, 0.3, 0.28, 0.06]) / 4 + 0.02
                blade_strip(g, q, S, w, (k, k + 0.05), r.random(), nrm(np.tile(UP * 0.85 + o * 0.35, (s, 1))), ao=(0.4, 1))
            lods.append((None, g.get()))
        write(f"grass_tuft_{'ab'[v]}", "grass", None, lods, "grass", 0, leaves=tex, rough=0.65)


SETS = [(f"{f.__name__}_{'abc'[v]}", f, v) for f, k in ((pine, 3), (cypress, 3), (olive, 3), (oak, 3), (citrus, 2), (jacaranda, 3), (oleander, 2), (blossom, 3), (datepalm, 3), (fanpalm, 2)) for v in range(k)]
if __name__ == "__main__":
    want = sys.argv[1:]
    j = f"{P}/plants.json"
    if os.path.exists(j):
        INFO = json.load(open(j))["plants"]
    from glob import glob
    for f in sorted(glob(f"{TMP}/cards/*.npy")):
        s = os.path.basename(f)[:-4]
        t = f"{P}/tex/{s}_leaves.png"
        if not os.path.exists(t) or os.path.getmtime(t) < max(os.path.getmtime(f), os.path.getmtime(__file__)):
            leaf_texture(s)
    for n, f, v in SETS:
        if not want or any(n.startswith(w) for w in want):
            f(v)
    for f in (shrubs, clumps, solids):
        if not want or f.__name__ in want:
            f()
    json.dump(dict(plants=INFO), open(j, "w"), indent=1)
