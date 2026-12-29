# SPDX-License-Identifier: Apache-2.0
"""Blender: leaf cards of the plants of the west: a cool coast, dry cliffs and the desert behind them.
blender -b -P west_cards.py -- [species...]   writes TMP/cards/<species>.npy like cards.py"""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import cards
from cards import G, UP, Z, bloom, fan, flower, hx, needles, path, puff, spray, twig, unit


def along(q, t, a):
    """Point and direction at the places a (0 to 1) of a shoot."""
    i = np.clip(a, 0, 1) * (len(q) - 1)
    P = np.stack([np.interp(i, np.arange(len(q)), q[:, c]) for c in range(3)], 1)
    return P, t[np.round(i).astype(int)]


def cords(m, q, t, sp, rng):
    """Cypress of the coast: blunt round cords on all sides, thick as a brush."""
    k = sp["per"]
    a = np.linspace(0.10, 1, k)
    P, T = along(q, t, a)
    R = unit(np.cross(T, rng.normal(0, 1, (k, 3))))
    for p, d, r, u in zip(P, T, R, a):
        L = sp["L"] * (1.1 - 0.5 * u) * rng.uniform(0.75, 1.2)
        q2, t2 = path(p, unit(d * 0.75 + r * 0.8), L, [0, 0.12, 0.10], 6)
        y = np.clip(0.25 + 0.6 * u + rng.normal(0, 0.22), 0, 1)
        c = sp["old"] * (1 - y) + sp["new"] * y
        twig(m, q2, sp["W"], c)
        n = 7
        P2, T2 = along(q2, t2, np.linspace(0.2, 1, n))
        R2 = unit(np.cross(T2, rng.normal(0, 1, (n, 3))))
        m.leaves(P2, T2 * 0.9 + R2 * 0.7, Z + rng.normal(0, 0.4, (n, 3)), L * 0.42 * rng.uniform(0.7, 1.15, n), sp["W"], c * 0.78, c * 1.25, "scale", 0.5, 0, rows=4, rng=rng, var=0.10)


def fingers(m, q, t, sp, rng):
    """Ice plant: thick three-sided leaves in pairs, red where the sun and the salt reach them."""
    k = sp["per"]
    a = np.repeat(np.linspace(0.15, 1, k // 2), 2)[:k]
    P, T = along(q, t, a)
    R = unit(np.cross(T, rng.normal(0, 1, (k, 3))) + Z * 0.35)
    red = np.clip(rng.normal(sp["red"], 0.24, (k, 1)), 0, 1)
    c0 = sp["old"] * (1 - red * 0.35) + sp["tan"] * red * 0.35
    c1 = sp["new"] * (1 - red) + sp["tan"] * red
    m.leaves(P, T * 0.55 + R + UP * 0.15, Z * 0.8 + rng.normal(0, 0.35, (k, 3)), sp["L"] * rng.uniform(0.75, 1.1, k), sp["W"], c0, c1, "needle", 1.1, -0.14, rows=6, rng=rng, var=0.08, rib=0.25)


def sickles(m, q, t, sp, rng):
    """Gum tree: long curved leaves that hang edge down from the shoot."""
    k = sp["per"]
    a = np.linspace(0.12, 1, k)
    P, T = along(q, t, a)
    R = unit(np.cross(T, rng.normal(0, 1, (k, 3))))
    D = unit(T * 0.35 + R * 0.75 - UP * rng.uniform(0.35, 1.15, (k, 1)))
    y = np.clip(a + rng.normal(0, 0.28, k), 0, 1)[:, None]
    c = sp["old"] * (1 - y) + sp["new"] * y
    side = unit(np.cross(D, Z + rng.normal(0, 0.5, (k, 3))))
    m.leaves(P, D, unit(Z + side * 0.4), sp["L"] * rng.uniform(0.7, 1.15, k), sp["W"], c * 0.85, c * 1.12, "lance", 0.25, rng.uniform(-0.2, 0.32, k), rows=6, rng=rng, var=0.12)


def haze(m, q, t, sp, rng):
    """Desert shrub or tree: short side twigs any way, each with small leaves in pairs, no order in it."""
    n, k = sp["twigs"], sp["per"]
    P, T = along(q, t, rng.uniform(0.25, 1, n))
    for p, d in zip(P, T):
        d = unit(d * 0.7 + rng.normal(0, 0.75, 3) - UP * sp["hang"] * rng.random())
        q2, t2 = path(p, d, sp["reach"] * rng.uniform(0.6, 1.2), np.array([0, -0.25 * sp["hang"], 0]) + rng.normal(0, 0.2, 3), 6)
        twig(m, q2, 0.005, sp["wood"])
        a = np.repeat(np.linspace(sp["bare"], 1, k // 2), 2)
        A, B = along(q2, t2, a)
        S = unit(np.cross(B, unit(Z + rng.normal(0, 0.5, 3)))) * np.tile([[1.0], [-1.0]], (k // 2, 1))
        y = np.clip(rng.random() * 0.7 + rng.random((k, 1)) * 0.4, 0, 1)
        c = sp["old"] * (1 - y) + sp["new"] * y
        m.leaves(A, B * 0.6 + S, unit(Z + rng.normal(0, 0.4, (k, 3))), sp["L"] * rng.uniform(0.7, 1.15, k), sp["W"], c * 0.85, c * 1.12, sp["leaf"], 0.2, 0.05, rows=3, rng=rng, var=0.12)


def pompons(n, r, c0, c1):
    """Heads of tiny flowers on short stalks."""
    def f(m, p, t, sp, rng):
        for _ in range(n):
            o = p + unit(t + rng.normal(0, 0.6, 3) + Z * 0.5) * rng.uniform(0.05, 0.17)
            k = 34
            d = unit(rng.normal(0, 1, (k, 3)) + Z * 0.4)
            y = rng.random((k, 1))
            m.leaves(o + d * r * 0.4, d, Z + rng.normal(0, 0.4, (k, 3)), r * 0.7, r * 0.22, (c0 * (1 - y) + c1 * y) * 0.85, c0 * (1 - y) + c1 * y, "ellip", 0.2, 0, rows=4, rng=rng)
    return f


CYPRESS = G(shoots=44, side=22, per=11, L=0.22, W=0.0135, old=hx("1c3122"), new=hx("4d6340"), wood=hx("6d665c"), tip=cords)
PINE = G(shoots=30, side=17, per=92, L=0.235, W=0.0075, old=hx("1d3a20"), new=hx("577a3c"), wood=hx("5a4636"), tip=needles)
BRUSH = G(shoots=62, side=26, per=13, L=0.105, W=0.034, old=hx("2f4a26"), new=hx("6f8a4a"), wood=hx("5c4a38"), shape="obov", fold=0.35)
SAGE = G(shoots=54, side=24, per=16, L=0.14, W=0.016, old=hx("5a6b50"), new=hx("9aa98a"), wood=hx("6b5a48"), shape="lance", fold=0.3)
RUST = dict(SAGE, bloom=pompons(3, 0.060, hx("d8b79a"), hx("9c5a3c")), bloom_p=0.6)
GOLDEN = dict(BRUSH, bloom=pompons(3, 0.050, hx("d9b43a"), hx("f0d768")), bloom_p=0.35)
ICE = G(shoots=110, side=24, per=12, L=0.135, W=0.017, old=hx("4a7038"), new=hx("86ab58"), tan=hx("a8452e"), red=-0.12, wood=hx("7a4a3a"), tip=fingers)
MAGENTA = dict(ICE, bloom=bloom(1, 0.02, 0.095, hx("a83a72"), hx("d978ae"), hx("f3e08a"), 22, -0.12, 0.11), bloom_p=0.16)
YELLOW = dict(ICE, red=0.16, bloom=bloom(1, 0.02, 0.095, hx("dcc668"), hx("f0e6b0"), hx("e0b83a"), 22, -0.12, 0.11), bloom_p=0.12)
GREY = G(shoots=17, side=11, per=74, L=0.36, W=0.0078, old=hx("4a5f4a"), new=hx("9aac86"), wood=hx("6a5648"), tip=needles)
GUM = G(shoots=30, side=17, per=13, L=0.28, W=0.026, old=hx("4c6048"), new=hx("93a376"), wood=hx("8a6a50"), tip=sickles)
CREOSOTE = G(shoots=26, side=15, twigs=6, per=10, reach=0.24, hang=0.1, bare=0.45, L=0.050, W=0.017, leaf="obov", old=hx("4a5a26"), new=hx("94a04a"), wood=hx("6a6054"), tip=haze)
CREOSOTE_F = dict(CREOSOTE, bloom=bloom(2, 0.05, 0.050, hx("d8b020"), hx("f2d648"), None, 5, -0.1, 0.4), bloom_p=0.5)
MESQUITE = G(shoots=30, side=17, twigs=6, per=22, reach=0.30, hang=0.8, bare=0.12, L=0.056, W=0.0095, leaf="lance", old=hx("3c5024"), new=hx("7f9250"), wood=hx("4a3c30"), tip=haze)
CABBAGE = dict(n=44, W=0.050, stem=hx("8f9a5a"), old=hx("4f6b3c"), new=hx("93a868"))

cards.SPECIES = {
    "cabbagepalm": [(fan, CABBAGE), (fan, dict(CABBAGE, n=40, old=hx("5a7545"), new=hx("a0b276"))), (fan, dict(CABBAGE, n=46)), (fan, dict(CABBAGE, n=34, W=0.044, stem=hx("9a7f58"), old=hx("86704a"), new=hx("b8a078")))],
    "greypine": [(puff, GREY), (puff, GREY), (spray, GREY), (puff, dict(GREY, shoots=13))],
    "eucalyptus": [(puff, GUM), (puff, GUM), (spray, GUM), (spray, dict(GUM, side=12))],
    "creosote": [(spray, CREOSOTE), (spray, CREOSOTE_F), (puff, CREOSOTE), (puff, CREOSOTE_F)],
    "mesquite": [(puff, MESQUITE), (puff, MESQUITE), (spray, MESQUITE), (puff, dict(MESQUITE, shoots=22))],
    "windcypress": [(puff, CYPRESS), (puff, CYPRESS), (spray, CYPRESS), (puff, dict(CYPRESS, shoots=34))],
    "coastpine": [(puff, PINE), (puff, PINE), (spray, PINE), (puff, PINE)],
    "coastscrub": [(puff, BRUSH), (puff, GOLDEN), (puff, SAGE), (puff, RUST)],
    "iceplant": [(puff, ICE), (puff, MAGENTA), (puff, YELLOW), (puff, dict(ICE, red=0.55))],
}

if __name__ == "__main__":
    cards.main()
