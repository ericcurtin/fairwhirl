# SPDX-License-Identifier: Apache-2.0
"""Build the plants of a cool western coast from the cards of west_cards.py.
python3 west_plants.py [name prefix...]   writes plants/*.glb, their textures and plants_west.json
Trees that the wind has shaped lean to +x of the model."""
import json, os, sys, zlib
import numpy as np
import plants
from common import *
from plants import P, UP, Geo, INFO, crown, curve, finish, heap, leaf_texture, mound, nrm, tube, write

R = np.random.default_rng
SPECIES = ("windcypress", "coastpine", "coastscrub", "iceplant")
plants.BARK.update(silver=("bark_willow", "a7a196", 0.95, 0.12), darkpine=("pine_bark", "5f4c40", 0.95, 0.4))
plants.TINT.update(windcypress=np.array([1.62, 1.52, 1.35]), coastpine=np.array([1.02, 0.92, 0.95]), coastscrub=np.array([1.2, 1.2, 1.1]), iceplant=np.array([1.15, 1.15, 1.1]))


def wavy(p, q, r, n, amp):
    """A crooked line from p to q."""
    t = np.linspace(0, 1, n)[:, None]
    o = r.normal(0, 1, (n, 3)) * amp * np.linalg.norm(q - p)
    o[0] = o[-1] = 0
    return p + (q - p) * t + o


def skeleton(b, stems, plates, r0, seed, detail, twigs, dead=(), vs=0.45, forks=(0.25, 0.92), least=18, crook=0.0):
    """Stems from one foot, a bough to every plate of leaves, twigs that fan out below it, and dead wood."""
    r = R(seed)
    lines, thick = [], []
    for i, (s, k) in enumerate(stems):
        s = np.asarray(s, float)
        if crook:
            bend = np.random.default_rng(seed + 31 + i).normal(0, crook, s.shape) * [1, 0.3, 1]
            bend[:2] = 0
            s = s + bend
        q = curve(s, 12 if detail else 6)
        w = r0 * k * np.linspace(1, 0.34, len(q)) ** 0.85
        tube(b, q, w, 10 if detail else 5, 0, vs, 2, 0.8 if detail else 0)
        fine = curve(s, 40)
        lines.append(fine)
        thick.append(r0 * k * np.linspace(1, 0.34, 40) ** 0.85)
    c, rr = plates
    big = np.argsort(-rr[:, 0] * rr[:, 2])[:least]
    ph = R(seed + 9).random(len(c)) * 0.9 + 0.05
    for i, (cc, rad) in enumerate(zip(c, rr)):
        # the boughs rise: they leave a stem below the plate they carry
        best = None
        for L, w in zip(lines, thick):
            u = np.linspace(0, 1, len(L))
            d = cc - L
            flat = np.hypot(d[:, 0], d[:, 2])
            cost = np.linalg.norm(d, axis=1) + 2.5 * np.maximum(0, 0.35 * flat - d[:, 1]) + 90 * ((u < forks[0]) | (u > forks[1]))
            j = int(np.argmin(cost + r.uniform(0, 0.4, len(L))))
            if best is None or cost[j] < best[0]:
                best = cost[j], L, w, j
        _, L, w, j = best
        p, t = L[j], nrm(L[min(j + 1, len(L) - 1)] - L[max(j - 1, 0)])
        en = cc - UP * rad[1] * 0.35
        far = np.linalg.norm(en - p)
        a = p + t * far * 0.22 + (en - p) * 0.20
        m = p + (en - p) * 0.62 + UP * far * 0.03
        k = r.normal(0, 0.05, (2, 3)) * far
        w0 = min(w[j] * 0.80, 0.035 + 0.052 * rad[0] + 0.010 * far)
        if not detail and i not in big:
            continue
        q = curve([p - t * w0, a + k[0], m + k[1], en], 6 if detail else 4)
        tube(b, q, np.linspace(w0, w0 * 0.42, len(q)), 5 if detail else 3, ph[i] * 0.999, vs)
        for e in range(twigs if detail else 0):
            g = (e + r.uniform(-0.3, 0.3)) / twigs * 2 * np.pi
            s = q[r.integers(3, 5)]
            tip = cc + np.array([np.cos(g), r.uniform(-0.1, 0.35), np.sin(g)]) * rad * 0.82
            tube(b, curve(wavy(s, tip, r, 3, 0.06), 3), np.linspace(w0 * 0.45, w0 * 0.12, 3), 3, ph[i] * 0.999, vs)
    for s, w0 in dead if detail else dead[:2]:
        q = curve(s, 7 if detail else 3)
        tube(b, q, np.linspace(w0, w0 * 0.12, len(q)), 5 if detail else 3, 0.5, vs)
        for _ in range(3 if detail else 0):
            j = r.integers(2, 6)
            o = q[j] + (q[-1] - q[0]) * r.uniform(0.12, 0.25) + r.normal(0, 0.16, 3) * np.linalg.norm(q[-1] - q[0])
            tube(b, curve(wavy(q[j], o, r, 3, 0.06), 3), np.linspace(w0 * 0.4, w0 * 0.06, 3), 3, 0.5, vs)
    return ph


def grown(name, sp, bark, stems, plates, r0, n0, size, n1, twigs=4, dead=(), k_ao=0.34, bend=0.68, wide=1.45, least=18, forks=(0.25, 0.92), vs=0.45, crook=0.0, **kw):
    c, rr = plates
    seed = zlib.crc32(name.encode())
    H = float((c[:, 1] + rr[:, 1]).max())
    Rm = float((np.hypot(c[:, 0], c[:, 2]) + rr[:, 0]).max())
    lods = []
    for d in (1, 0):
        b, l = Geo(), Geo()
        ph = skeleton(b, stems, plates, r0, seed, d, twigs, dead, vs, forks, least, crook)
        crown(l, plates, n0 if d else n1, size if d else size * wide, R(seed + 5), quad=not d, phases=ph, **kw)
        lods.append((finish(b.get(), plates, H, Rm, k_ao * 0.5, 0, False), finish(l.get(), plates, H, Rm, k_ao, bend, True)))
    write(name, sp, bark, lods, "tree", r0)


def tables(rows, r, flat):
    """Plates in storeys. rows: (count, height, middle x, reach x, reach z, size, inner share)."""
    C, S = [], []
    for n, y, x, rx, rz, s, inner in rows:
        i = np.arange(n) + 0.5
        q = np.sqrt(inner + (1 - inner) * i / n)
        a = i * 2.39996 + r.random() * 6
        w = s * r.uniform(0.62, 1.30, n)
        q = q * r.uniform(0.80, 1.16, n)
        C.append(np.column_stack([x + q * np.cos(a) * rx, y - 0.10 * y * q ** 2 * 0.5 + r.normal(0, 0.026, n) * y, q * np.sin(a) * rz]))
        S.append(np.column_stack([w * 1.22, w * flat, w * 0.90]))
    return np.vstack(C), np.vstack(S)


def windcypress(v):
    r = R(700 + v)
    look = dict(mix=(0, 1, 3), edge=(2,), edge_p=0.34, tilt=0.42, dome=0.22, depth=0.80, twigs=2, crook=0.32)
    if v == 0:
        # leaning, three stems, storeys that stream away from the sea
        stems = [([[0, -0.4, 0], [0.5, 1.6, 0.1], [0.9, 4.0, -0.5], [2.6, 7.4, -0.3], [4.2, 11.6, -0.6]], 1.0),
                 ([[0.1, -0.3, 0.1], [-0.3, 1.8, 0.7], [0.2, 4.6, 1.8], [1.0, 8.0, 2.6], [2.0, 11.4, 3.3]], 0.72),
                 ([[0.0, -0.3, -0.1], [-0.6, 1.5, -0.7], [-1.0, 4.4, -1.7], [-0.4, 7.8, -2.7], [0.4, 10.8, -3.4]], 0.66)]
        plates = tables([(12, 14.2, 2.6, 5.8, 4.4, 1.80, 0.0), (9, 11.3, 4.0, 6.0, 5.0, 1.55, 0.45), (6, 8.3, 5.4, 4.8, 4.4, 1.30, 0.50), (3, 5.9, 6.6, 2.8, 2.8, 1.00, 0.6)], r, 0.27)
        dead = [([[-0.6, 4.6, -1.5], [-2.0, 6.2, -1.7], [-3.1, 6.8, -1.2], [-4.4, 8.2, -1.5]], 0.13), ([[0.1, 4.4, 1.7], [-1.4, 5.4, 2.4], [-2.5, 7.0, 2.6], [-3.6, 7.3, 3.2]], 0.12),
                ([[0.8, 3.6, -0.4], [-0.6, 4.4, -0.2], [-2.0, 4.4, 0.3], [-3.0, 5.0, 0.2]], 0.09)]
        grown("windcypress_a", "windcypress", "silver", stems, plates, 0.52, 772, 0.98, 215, dead=dead, k_ao=0.30, under=0.10, **look)
    elif v == 1:
        # upright and dense, a broad dome with a flat top
        stems = [([[0, -0.4, 0], [0.2, 2.4, 0.1], [-0.3, 6.0, 0.4], [0.4, 10.5, 0.2], [0.8, 15.6, 0.0]], 1.0),
                 ([[0.2, -0.3, 0.1], [0.9, 2.0, 0.7], [2.1, 5.2, 1.6], [3.4, 9.4, 2.5], [4.4, 13.6, 3.0]], 0.70),
                 ([[-0.2, -0.3, -0.1], [-0.7, 2.2, -0.6], [-1.7, 5.4, -1.5], [-2.6, 9.6, -2.4], [-3.4, 13.6, -3.2]], 0.70)]
        plates = tables([(12, 17.6, 1.0, 5.6, 5.0, 2.10, 0.0), (11, 14.2, 1.2, 7.4, 6.6, 1.85, 0.45), (8, 10.6, 1.8, 7.6, 6.6, 1.55, 0.60), (5, 7.3, 2.4, 6.4, 5.6, 1.20, 0.62)], r, 0.31)
        dead = [([[-1.2, 4.6, -1.2], [-3.0, 5.8, -1.0], [-4.4, 5.9, -1.8], [-5.8, 6.8, -1.6]], 0.12), ([[0.0, 4.4, 0.4], [-1.2, 5.2, 2.0], [-1.8, 5.5, 3.6], [-2.6, 6.4, 4.8]], 0.11)]
        grown("windcypress_b", "windcypress", "silver", stems, plates, 0.60, 750, 1.16, 228, dead=dead, k_ao=0.26, under=0.14, **look)
    else:
        # for the edge of cliffs: one heavy trunk thrown over by the wind, few torn tables, much bare wood
        stems = [([[0, -0.5, 0], [-0.25, 0.9, 0.1], [0.5, 2.3, 0.25], [1.5, 4.1, -0.1], [3.4, 6.2, 0.1], [4.6, 7.4, -0.2]], 1.0),
                 ([[-0.15, 0.4, 0.05], [-0.1, 1.9, 0.7], [0.1, 3.8, 1.3], [0.9, 6.0, 1.5]], 0.56)]
        plates = tables([(8, 8.5, 3.0, 4.6, 2.4, 1.25, 0.0), (5, 6.7, 5.2, 3.0, 2.8, 1.05, 0.35), (2, 5.0, 6.8, 1.2, 1.7, 0.80, 0.5)], r, 0.26)
        dead = [([[0.0, 3.2, 1.1], [-1.2, 4.3, 1.4], [-1.7, 5.6, 1.1], [-2.9, 6.5, 1.5]], 0.11), ([[0.4, 2.1, 0.2], [-0.9, 2.9, -0.5], [-1.9, 2.9, -0.9], [-2.9, 3.6, -0.8]], 0.12),
                ([[1.4, 4.0, -0.1], [0.4, 5.4, -0.9], [-0.2, 5.8, -1.7], [-1.0, 7.0, -1.9]], 0.10), ([[2.4, 5.0, 0.0], [3.2, 4.6, -1.4], [4.4, 4.5, -2.2], [5.2, 3.9, -2.6]], 0.08)]
        grown("windcypress_c", "windcypress", "silver", stems, plates, 0.46, 600, 0.76, 170, dead=dead, k_ao=0.36, under=0.08, vs=0.6, **look)


def coastpine(v):
    """Tall and dark: a straight pole, bare below, then whorls of rising boughs with rounded clumps."""
    r = R(720 + v)
    H, W, lo = [(25.0, 4.9, 0.50), (20.0, 5.4, 0.38)][v]
    s = r.normal(0, 0.5, 2)
    trunk = [[0, -0.4, 0], [s[0] * 0.4, H * 0.22, -s[1] * 0.3], [s[0], H * 0.48, s[1]], [s[0] * 0.4, H * 0.74, s[1] * 0.6], [s[0] * 0.9, H * 0.95, s[1]]]
    n = [25, 26][v]
    h = (np.arange(n) + 0.5) / n
    a = np.arange(n) * 2.39996 + r.random() * 6
    q = W * np.interp(h, [0, 0.25, 0.6, 0.85, 1], [0.70, 1.0, 0.84, 0.50, 0.06]) * np.where(np.arange(n) % 3 == 0, 0.55, 1.0) * r.uniform(0.80, 1.18, n)
    c = np.column_stack([np.cos(a) * q * 0.90 + s[0] * 0.8, H * (lo + (0.95 - lo) * h) + r.normal(0, 0.25, n), np.sin(a) * q * 0.90 + s[1] * 0.8])
    w = W * r.uniform(0.20, 0.33, n)
    plates = c, np.column_stack([w, w * 0.50, w])
    dead = []
    for i in range(7):
        g, y = r.random() * 6.3, H * r.uniform(lo * 0.45, lo * 1.05)
        o = np.array([np.cos(g), 0, np.sin(g)])
        p = np.array([s[0] * 0.8, y, s[1] * 0.6])
        dead.append(([p, p + o * 0.9 + UP * 0.1, p + o * r.uniform(1.6, 2.8) - UP * r.uniform(0.0, 0.5)], 0.055))
    grown(f"coastpine_{'ab'[v]}", "coastpine", "darkpine", [(trunk, 1.0)], plates, [0.42, 0.40][v], [805, 780][v], W * 0.203, 240, twigs=3, dead=dead, k_ao=0.27, bend=0.70, least=16, forks=(0.30, 0.97), vs=0.35,
          mix=(0, 1, 2, 3), edge=(2,), edge_p=0.46, tilt=0.55, dome=0.25, under=0.30, up=0.8, depth=0.78)


def coastscrub(v):
    """Low brush that the wind keeps short: a green with gold heads, b grey sage with rust."""
    lobes = [heap(13, R(741), 1.25, 1.05, 0.62, 0.8), heap(14, R(742), 1.35, 0.80, 0.55, 0.8)][v]
    mound(f"coastscrub_{'ab'[v]}", "coastscrub", lobes, [330, 330][v], [85, 85][v], [0.34, 0.32][v], 743 + v, k_ao=0.9, mix=[(0, 0, 1), (2, 2, 3)][v], edge=[(0, 1), (2, 3)][v], edge_p=0.0, tilt=0.55, under=0.2, bend=0.72)


def iceplant(v):
    """A thick mat with a ragged edge. The game lays it on the slope."""
    r = R(751 + v)
    lods = []
    for d in (1, 0):
        l = Geo()
        n = 120 if d else 34
        k = np.arange(n) + 0.5
        a = k * 2.39996 + v
        rim = 1 + 0.22 * np.sin(a * 2 + v) + 0.14 * np.sin(a * 3 + 1) + 0.08 * np.sin(a * 5)
        q = np.sqrt(k / n)
        lump = 0.16 + 0.05 * np.sin(q * 9 + a)
        x, y = q * rim * 1.45 * np.cos(a), q * rim * 1.45 * np.sin(a) * [1, 0.8][v]
        C = np.column_stack([x, lump * (1 - q ** 4) + 0.015, y])
        N = nrm(np.column_stack([np.cos(a) * q ** 3 * 0.8, np.ones(n), np.sin(a) * q ** 3 * 0.8]) + r.normal(0, 0.20, (n, 3)))
        S = (0.25 if d else 0.45) * r.uniform(0.8, 1.2, n)
        cells = r.choice([(0, 0, 0, 1, 0, 3), (0, 0, 2, 0, 0, 3)][v], n)
        plants.cards(l, C, N, nrm(r.normal(0, 1, (n, 3)) * [1, 0, 1]), S, cells, r.random(n), 0.16, quad=not d)
        m = l.get()
        m["c"][:, 0] = 0.05
        m["c"][:, 2] = np.clip(0.62 + m["v"][:, 1] * 2.0, 0, 1)
        m["n"] = nrm(m["n"] * 0.45 + UP * 0.55)
        lods.append((None, m))
    write(f"iceplant_{'ab'[v]}", "iceplant", None, lods, "shrub", 0, rough=0.5)


SETS = [(windcypress, 3), (coastpine, 2), (coastscrub, 2), (iceplant, 2)]

if __name__ == "__main__":
    want = sys.argv[1:]
    j = f"{P}/plants_west.json"
    if os.path.exists(j):
        INFO.update(json.load(open(j))["plants"])
    for s in SPECIES:
        f, t = f"{TMP}/cards/{s}.npy", f"{P}/tex/{s}_leaves.png"
        if not os.path.exists(t) or os.path.getmtime(t) < max(os.path.getmtime(f), os.path.getmtime(__file__)) and os.environ.get("TINT"):
            leaf_texture(s)
    for f, k in SETS:
        for v in range(k):
            if not want or any(f.__name__.startswith(w) for w in want):
                f(v)
    json.dump(dict(plants=INFO), open(j, "w"), indent=1)
