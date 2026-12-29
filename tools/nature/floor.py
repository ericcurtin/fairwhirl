# SPDX-License-Identifier: Apache-2.0
"""Blender: bake seamless floors of modelled leaves, needles and stems seen from above.
blender -b -P floor.py -- [names...]   writes TMP/bake/<name>.npz"""
import os, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cards import Mesh, hx, setup, unit
from common import fnoise
from rough import bake, tiled


def spread(r, k, lo, hi):
    return np.column_stack([r.uniform(-1, 1, (k, 2)), r.uniform(lo, hi, k)])


def at(f, P):
    i = ((P[:, :2] * 0.5 + 0.5) % 1 * len(f)).astype(int)
    return f[i[:, 1], i[:, 0]]


def ways(a, up):
    return np.column_stack([np.cos(a), np.sin(a), up])


def up_normals(r, k, wild):
    n = unit(np.array([0, 0, 1.0]) + r.normal(0, wild, (k, 3)))
    n[:, 2] = np.abs(n[:, 2])
    return n


def pick(r, k, colours, shares, var=0.12):
    c = np.array([hx(x) for x in colours])[r.choice(len(colours), k, p=np.array(shares) / sum(shares))]
    return c * r.normal(1, var, (k, 1)) * r.normal(1, var * 0.3, (k, 3))


def links(m, r):
    """Thin fescue, straw above and green at the foot."""
    f = fnoise(256, 3.2, 21, 2, 40)
    for k, (lo, hi), up, W, cs, sh, dark in (
        (9000, (0.05, 0.10), (0.2, 0.9), (0.0022, 0.0040), ("6f7f35", "8c9444"), (1, 1), 0.7),
        (24000, (0.08, 0.17), (0.25, 1.0), (0.0013, 0.0026), ("c4a862", "dcc383", "b39a56", "a3a052"), (4, 4, 2, 2), 0.75),
        (1500, (0.14, 0.24), (0.3, 0.8), (0.0012, 0.0020), ("c99a6a", "e6d2a0"), (1, 1), 0.9),
    ):
        P = spread(r, k, -0.02, 0.05)
        a = (at(f, P) - 0.5) * 14 + r.normal(0, 0.75, k)
        D = ways(a, r.uniform(*up, k))
        c = pick(r, k, cs, sh)
        n = up_normals(r, k, 0.2)
        tiled(m, P, D, n, r.uniform(lo, hi, k), r.uniform(*W, k), c * dark, np.clip(c * 1.12, 0, 1), "blade", 0.3, 0.5, rows=5)
    return "8a7a45"


def heather(m, r):
    """Low wiry stems with small leaves, the tips in bloom in patches."""
    f, g = fnoise(256, 3.0, 31, 3, 40), fnoise(256, 2.6, 32, 2, 24)
    k, n = 16000, 12
    P = spread(r, k, -0.03, 0.02)
    a = (at(f, P) - 0.5) * 16 + r.normal(0, 0.9, k)
    D = unit(ways(a, r.uniform(0.5, 1.6, k)))
    L = r.uniform(0.06, 0.11, k)
    bloom = np.clip((at(g, P) - 0.40) * 5 + r.normal(0, 0.3, k), 0, 1)
    twig = pick(r, k, ("4b3626", "5e4632"), (1, 1))
    tiled(m, P, D, up_normals(r, k, 0.2), L, np.full(k, 0.0016), twig, twig, "needle", 0.3, 0.1, rows=3)
    for j in range(n):
        t = (j + 0.5) / n
        w = r.uniform(0, 6.3, k)
        side = ways(w, r.uniform(-0.1, 0.8, k))
        q = P + D * (L * t)[:, None]
        flower = r.random(k) < (0.30 + 0.70 * bloom) * np.clip((t - 0.25) * 3, 0, 1)
        c = np.where(flower[:, None], pick(r, k, ("a5569a", "c07ab8", "85447e", "d29cca"), (4, 3, 3, 1)), pick(r, k, ("5b5a30", "6d5a38", "74683c", "4a4a28"), (3, 3, 2, 2)))
        size = np.where(flower, r.uniform(0.010, 0.016, k), r.uniform(0.008, 0.016, k))
        tiled(m, q, unit(side + D * 0.5), up_normals(r, k, 0.4), size, size * np.where(flower, 0.42, 0.20), c * 0.8, np.clip(c * 1.2, 0, 1), "ellip", 0.4, 0.1, rows=4)
    return "4a4228"


def needles(m, r):
    """A mat of fallen pine needles, two by two, with a few twigs."""
    f = fnoise(256, 2.6, 41, 2, 40)
    k = 17000
    P = spread(r, k, -0.025, 0.02)
    a = (at(f, P) - 0.5) * 12 + r.normal(0, 1.1, k)
    c = pick(r, k, ("a56a35", "c98d50", "8a5429", "dba869", "7d7f3c"), (5, 4, 4, 2, 0.35), 0.16)
    L, bend, n = r.uniform(0.07, 0.12, k), r.normal(0, 0.12, k), up_normals(r, k, 0.35)
    for s in (-1, 1):
        D = ways(a + s * r.uniform(0.03, 0.22, k), bend)
        tiled(m, P, D, n, L * r.uniform(0.92, 1.05, k), np.full(k, 0.0019), c * 0.8, np.clip(c * 1.15, 0, 1), "needle", 0.5, 0.06, rows=4)
    k = 130
    c = pick(r, k, ("5d4633", "77604a"), (1, 1))
    tiled(m, spread(r, k, 0.0, 0.02), ways(r.uniform(0, 6.3, k), r.normal(0, 0.06, k)), up_normals(r, k, 0.2), r.uniform(0.06, 0.28, k), r.uniform(0.003, 0.006, k), c * 0.9, c, "needle", 0.9, 0.05, rows=5)
    return "4a3220"


def maple(m, P, a, up, n, L, c, r):
    """Five pointed lobes from one stalk."""
    for t, s in ((-1.65, 0.6), (-0.78, 0.88), (0, 1.0), (0.78, 0.88), (1.65, 0.6)):
        tiled(m, P, ways(a + t, up), n, L * s, L * s * 0.36, c * 0.86, np.clip(c * 1.12, 0, 1), "ovate", 0.12, 0.12, rows=6)
    tiled(m, P, ways(a + np.pi, up), n, L * 0.7, L * 0.018, c * 0.6, c * 0.6, "needle", 0.4, 0.1, rows=3)


def leaves(m, r):
    """Fallen leaves in orange and gold."""
    cs, sh = ("e0861c", "f0b232", "c9531d", "a8622a", "d99a2c", "8f5a30", "b8351c", "b9a13c"), (5, 6, 4, 4, 5, 3, 1.6, 1)
    k = 3400
    P = spread(r, k, -0.03, 0.035)
    # Dull and brown below, fresh on top.
    c = pick(r, k, cs, sh, 0.14) * (0.45 + 0.6 * (P[:, 2:] + 0.03) / 0.065)
    tiled(m, P, ways(r.uniform(0, 6.3, k), r.normal(0, 0.12, k)), up_normals(r, k, 0.22), r.uniform(0.06, 0.10, k), r.uniform(0.016, 0.028, k), c * 0.85, np.clip(c * 1.12, 0, 1), "ovate", 0.25, 0.2, rows=7)
    k = 1500
    P = spread(r, k, -0.02, 0.04)
    c = pick(r, k, cs, sh, 0.14) * (0.5 + 0.55 * (P[:, 2:] + 0.02) / 0.06)
    maple(m, P, r.uniform(0, 6.3, k), r.normal(0, 0.12, k), up_normals(r, k, 0.18), r.uniform(0.045, 0.075, k), c, r)
    return "3d2a1a"


def jungle(m, r):
    """Dead broad leaves under small green plants."""
    k = 2300
    P = spread(r, k, -0.025, 0.0)
    c = pick(r, k, ("54431f", "6f5a30", "3f3519", "7f6c3c"), (4, 3, 4, 1), 0.18)
    tiled(m, P, ways(r.uniform(0, 6.3, k), r.normal(0, 0.1, k)), up_normals(r, k, 0.25), r.uniform(0.09, 0.17, k), r.uniform(0.022, 0.040, k), c * 0.85, c * 1.1, "ellip", 0.3, 0.2, rows=7)
    g = fnoise(256, 2.8, 52, 2, 20)
    k = 1900
    P = spread(r, k, 0.0, 0.04)
    P = P[at(g, P) + r.normal(0, 0.06, k) > 0.42]
    k = len(P)
    c = pick(r, k, ("2f5f22", "447a2c", "26501f", "5f9238"), (4, 4, 3, 1.5))
    a, n = r.uniform(0, 6.3, k), 6
    size = r.uniform(0.022, 0.075, k)
    for j in range(n):
        d = ways(a + j * 6.283 / n + r.normal(0, 0.2, k), r.uniform(0.0, 0.5, k))
        tiled(m, P, d, up_normals(r, k, 0.2), size * r.uniform(0.7, 1.1, k), size * 0.26, c * 0.7, np.clip(c * 1.2, 0, 1), "ovate", 0.3, 0.3, rows=7)
    return "2a2015"


FLOORS = {"links": links, "heather": heather, "needles": needles, "leaves": leaves, "jungle": jungle}
if __name__ == "__main__":
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for i, (name, f) in enumerate(FLOORS.items()):
        if not want or name in want:
            s, cam, mat = setup()
            m = Mesh()
            soil = f(m, np.random.default_rng(60 + i))
            bake(name, s, cam, mat, m, soil)
