# SPDX-License-Identifier: Apache-2.0
"""Tiling ground textures: <name>_c.jpg, <name>_n.jpg, <name>_r.jpg (AO, roughness, height), and the utility maps."""
import glob, json, os, sys
import numpy as np
from common import *

G = f"{OUT}/ground"


def ph(i, n):
    d = f"{SRC}/tex/{i}/"
    f = lambda k: glob.glob(d + k + ".*")[0]
    return dict(c=lin(load(f("c"), n)), n=load(f("n"), n), r=load(f("r"), n, "L"), ao=load(f("ao"), n, "L"), h=load(f("h"), n, "L"))


def acg(i, n):
    d = f"{SRC}/acg/{i}/{i}_2K-JPG_"
    ao = d + "AmbientOcclusion.jpg"
    return dict(c=lin(load(d + "Color.jpg", n)), n=load(d + "NormalGL.jpg", n), r=load(d + "Roughness.jpg", n, "L"),
                ao=load(ao, n, "L") if os.path.exists(ao) else np.ones((n, n), np.float32), h=load(d + "Displacement.jpg", n, "L"))


def hexc(h):
    return lin(np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255)


def even(c, s):
    """Take out blotches larger than s pixels."""
    b = blur(c, s)
    return c / np.maximum(b, 1e-3) * c.mean((0, 1))


def recolour(c, target, contrast=1.0, keep=0.5):
    """Set the mean colour; keep = how much of the scan's own hue variation survives."""
    t = hexc(target)
    l = lum(c)
    d = (l / l.mean())[..., None] ** contrast
    hue = c / np.maximum(l, 1e-3)[..., None]
    hue = hue / hue.mean((0, 1))
    o = t * d * (1 + (hue - 1) * keep)
    return o * (t / o.mean((0, 1)))


def unit(h):
    lo, hi = np.percentile(h, [0.5, 99.5])
    return np.clip((h - lo) / (hi - lo + 1e-6), 0, 1)


def flat_n(n, k):
    v = n * 2 - 1
    v[..., :2] *= k
    return v / np.linalg.norm(v, axis=2, keepdims=True) * 0.5 + 0.5


def level(n, s):
    """Take slow waves out of a normal map, they show up as a grid when tiled."""
    v = n * 2 - 1
    v[..., :2] -= blur(v[..., :2], s)
    return v / np.linalg.norm(v, axis=2, keepdims=True) * 0.5 + 0.5


def mixn(a, b):
    a, b = a * 2 - 1, b * 2 - 1
    v = np.dstack([a[..., 0] + b[..., 0], a[..., 1] + b[..., 1], a[..., 2] * b[..., 2]])
    return v / np.linalg.norm(v, axis=2, keepdims=True) * 0.5 + 0.5


INFO = {}


def out(name, c, n, ao, r, h, metres, q=88):
    save(f"{G}/{name}_c.jpg", srgb(c), q)
    save(f"{G}/{name}_n.jpg", n, 84)
    save(f"{G}/{name}_r.jpg", np.dstack([ao, r, unit(h)]), 84)
    INFO[name] = dict(average=[round(float(x), 4) for x in np.clip(c, 0, 1).mean((0, 1))], tile_m=metres, size=c.shape[0])
    print(name, INFO[name])


def scan(name, m, target, metres, contrast=1.0, keep=0.5, ev=60, nk=1.0, rough=(0.0, 1.0), q=88):
    n = m["c"].shape[0]
    c = recolour(even(m["c"], ev * n / 1024), target, contrast, keep)
    out(name, c, flat_n(m["n"], nk), m["ao"], np.clip(rough[0] + m["r"] * rough[1], 0.05, 1), m["h"], metres, q)


def grass():
    f, g = acg("Grass005", 1024), acg("Grass008", 1024)
    f["n"], g["n"] = level(f["n"], 12), level(g["n"], 8)
    for m in (f, g):
        m["ao"] = np.clip(m["ao"] / np.maximum(blur(m["ao"], 10), 0.05) * 0.85, 0, 1)
    scan("fairway", f, "6fae38", 1.6, 0.75, 0.6, 14, 0.8, (0.35, 0.6))
    scan("green", g, "82c04c", 1.5, 0.55, 0.5, 10, 0.5, (0.3, 0.6))
    f = f"{TMP}/bake/rough.npz"
    if os.path.exists(f):
        z = np.load(f)
        n = z["c"].shape[0]
        c = recolour(even(z["c"], 90 * n / 1024), "568f2a", 0.9, 0.9)
        out("rough", c, level(z["n"], 60), z["ao"], np.full((n, n), 0.7, np.float32) + 0.15 * (1 - z["h"]), z["h"], 2.5)
    else:
        scan("rough", acg("Grass001", 2048), "568f2a", 2.0, 0.8, 0.6, 60, 1.0, (0.35, 0.6))


def raked(name, target, sparkle=0.2, smooth=None):
    """Raked bunker sand, and the untouched sand it starts from."""
    n = 2048
    s = acg("Ground093C", n)
    c = recolour(even(s["c"], 60), target, 0.8, 0.5)
    grain = fnoise(n, 0.4, 5, 60)
    c = c * (1 - sparkle / 2 + sparkle * grain[..., None])
    if smooth:
        out(smooth, c, flat_n(s["n"], 0.7), s["ao"], np.full((n, n), 0.9), s["h"], 3.0)
    # rake: parallel furrows with a slow wander and small breaks
    y, x = np.mgrid[0:n, 0:n] / n
    w = (fnoise(n, 4.5, 11, 1, 6) - 0.5) * 0.05
    j = (fnoise(n, 2.5, 12, 6, 60) - 0.5) * 0.006
    p = (y + w + j) * 40
    f = np.abs(p % 1 - 0.5) * 2
    ridge = np.clip(f, 0, 1) ** 0.8
    amp = 0.75 + 0.5 * (fnoise(n, 3, 13, 2, 20) - 0.5) * 2
    h = blur(ridge * amp, 2.5) + 0.10 * (s["h"] - 0.5) + 0.05 * (grain - 0.5)
    nn = mixn(normal_from_height(h, 9.0), flat_n(s["n"], 0.35))
    ao = np.clip(0.72 + 0.4 * unit(blur(h, 3)), 0, 1)
    c2 = c * (0.86 + 0.2 * unit(h))[..., None]
    out(name, c2 * (hexc(target) / c2.mean((0, 1))), nn, ao, np.full((n, n), 0.9), h, 3.0)


def sand():
    raked("sand", "eedfbe", smooth="sand_smooth")


def sands():
    raked("sand_white", "f6f0e4", 0.12)
    raked("sand_black", "45413f", 0.55)
    raked("sand_red", "cd7f50")


def beach():
    b = acg("Ground055S", 1024)
    d = acg("Ground061", 1024)
    c = recolour(even(b["c"], 50), "e6d2a4", 0.8, 0.5) * (0.92 + 0.16 * fnoise(1024, 0.5, 7, 40)[..., None])
    out("beach", c, flat_n(b["n"], 0.6), b["ao"], np.full((1024, 1024), 0.88), b["h"], 4.0)
    w = recolour(even(d["c"], 50), "a98c5e", 0.9, 0.5)
    out("beach_wet", w, flat_n(d["n"], 0.5), d["ao"], 0.22 + 0.25 * unit(d["h"]), d["h"], 4.0)
    s = acg("Ground096A", 1024)
    c = recolour(even(s["c"], 60), "d9cf9f", 0.9, 0.5)
    out("seabed", c, flat_n(s["n"], 0.8), s["ao"], np.full((1024, 1024), 0.8), s["h"], 5.0)


def stone():
    scan("rock_pale", ph("rock_boulder_dry", 1024), "dccbab", 2.0, 0.85, 0.6, 90, 1.0, (0.1, 0.9))
    scan("path", ph("stadium_limestone_gravel_floor", 1024), "dccfb2", 2.0, 0.85, 0.5, 60, 0.9)
    scan("dirt", ph("dirt_floor", 1024), "b98e5e", 2.0, 0.9, 0.6, 60, 0.9)
    scan("pebbles", ph("ganges_river_pebbles", 1024), "b7a990", 2.0, 0.85, 0.7, 90, 1.0, (0.0, 0.85))


def scrub():
    n = 1024
    d, g = ph("withered_grass", n), acg("Grass004", n)
    c = recolour(even(d["c"], 60), "b79f6a", 0.9, 0.5)
    k = recolour(even(g["c"], 60), "7f8d3f", 0.8, 0.7)
    m = np.clip((fnoise(n, 2.4, 31, 3, 90) - 0.5) * 5 + (g["h"] - 0.5) * 1.5 + 0.42, 0, 1)[..., None]
    c = c * (1 - m) + k * m
    nn = d["n"] * (1 - m) + g["n"] * m
    out("scrub", c, flat_n(nn, 1.0), d["ao"] * (1 - m[..., 0]) + g["ao"] * m[..., 0], np.full((n, n), 0.9), d["h"] * 0.5 + g["h"] * 0.5 * m[..., 0], 2.5)


def baked(name, target, metres, contrast=0.9, keep=0.9, rough=0.75, ev=120):
    """A floor baked by floor.py."""
    z = np.load(f"{TMP}/bake/{name}.npz")
    n = z["c"].shape[0]
    c = recolour(even(z["c"], ev * n / 1024), target, contrast, keep)
    out(name, c, level(z["n"], 60), z["ao"], np.full((n, n), rough, np.float32) + 0.15 * (1 - z["h"]), z["h"], metres)


def links():
    baked("links", "bfa968", 2.0)


def heather():
    baked("heather", "7a4f6c", 2.0)


def needles():
    baked("needles", "9a6a3c", 2.0)


def leaves():
    baked("leaves", "b8742c", 2.0)


def jungle():
    baked("jungle", "3f4a26", 2.5)


def desert():
    n = 1024
    a, b = ph("gravelly_sand", n), ph("dry_ground_rocks", n)
    c = recolour(even(a["c"], 50), "dbab74", 0.8, 0.5)
    k = recolour(even(b["c"], 40), "d6a76f", 0.6, 0.5)
    m = np.clip((fnoise(n, 2.0, 71, 5, 60) - 0.50) * 4 + (unit(b["h"]) - 0.5) * 2.5, 0, 1)[..., None]
    w = m[..., 0]
    o = c * (1 - m) + k * m
    out("desert", o, a["n"] * (1 - m) + b["n"] * m, a["ao"] * (1 - w) + b["ao"] * w, np.full((n, n), 0.92), a["h"] * (1 - w) * 0.5 + b["h"] * w, 3.0)


def lava():
    n = 2048
    a, b = acg("Rocks008", n), acg("Rock030", n)
    h = unit(a["h"])
    # Gas holes in the crust, rust where dust collects.
    d = cells(n, 9000, 72, 1)[..., 0]
    hole = np.clip(1 - d * 3.0, 0, 1) * (fnoise(n, 1.6, 73, 8, 200) > 0.47)
    hole = blur(hole, 1.2)
    c = recolour(even(a["c"], 60), "3f3733", 1.5, 0.3)
    c = c * (0.75 + 0.5 * unit(lum(b["c"])))[..., None] * (1 - 0.6 * hole)[..., None]
    rust = np.clip((fnoise(n, 2.2, 74, 3, 90) - 0.52) * 5, 0, 1) * (1 - h) * 0.7
    c = c * (1 - rust[..., None]) + hexc("6b4030") * rust[..., None] * (0.6 + 0.8 * unit(lum(a["c"])))[..., None]
    c = c * (0.55 + 0.6 * h ** 0.8)[..., None]
    nn = mixn(mixn(a["n"], flat_n(b["n"], 0.6)), normal_from_height(-hole, 5.0))
    out("lava", c * (hexc("3f3733") / c.mean((0, 1))), nn, np.clip(a["ao"] * (0.5 + 0.6 * h), 0, 1), np.full((n, n), 0.82) + 0.1 * hole, h - 0.15 * hole, 4.0)


def moss():
    n = 2048
    a, b = acg("Rocks008", n), acg("Moss002", n)
    h = unit(a["h"])
    s = recolour(even(a["c"], 60), "5a534c", 1.1, 0.4)
    # Thick cushions, thin where the stone comes through.
    puff = np.clip(1 - cells(n, 700, 75, 1)[..., 0] * 1.25, 0, 1) ** 0.5
    puff = blur(puff, 4) * 0.55 + unit(fnoise(n, 2.6, 76, 6, 80)) * 0.45
    m = np.clip((fnoise(n, 2.2, 77, 4, 40) - 0.33) * 7 + (puff - 0.5) * 2.2 - (h - 0.5) * 0.8, 0, 1)
    g = recolour(even(b["c"], 30), "95a03c", 1.0, 0.4)
    tint = fnoise(n, 2.4, 78, 2, 50)[..., None]
    g = g * (1 + (tint - 0.5) * [0.9, 0.35, 0.2]) * (0.62 + 0.55 * unit(puff))[..., None]
    k = m[..., None]
    bump = mixn(flat_n(b["n"], 0.8), normal_from_height(blur(puff * m, 2), 16.0))
    out("moss", s * (1 - k) + g * k, a["n"] * (1 - k) + bump * k, a["ao"] * (1 - m) + (0.55 + 0.45 * unit(puff)) * m, np.full((n, n), 0.9), h * 0.4 + m * (0.4 + 0.4 * puff), 4.0)


def rock_red():
    scan("rock_red", ph("cliff_side", 2048), "ab5f40", 9.0, 0.95, 0.6, 220, 1.0, (0.1, 0.9))


def rock_grey():
    scan("rock_grey", ph("marble_cliff_02", 2048), "98958f", 9.0, 0.85, 0.15, 120, 1.0, (0.1, 0.9))


def rock_black():
    scan("rock_black", ph("dark_rock", 2048), "454143", 9.0, 0.9, 0.35, 160, 1.0, (0.1, 0.85))


def snow():
    n = 1024
    a = acg("Snow010A", n)
    c = recolour(even(a["c"], 60), "e6ecf4", 0.6, 0.5) * (0.97 + 0.06 * fnoise(n, 0.4, 79, 60)[..., None])
    out("snow", c, flat_n(a["n"], 0.8), a["ao"], np.full((n, n), 0.75), a["h"], 4.0)


def cells(n, k, seed, order=2):
    from scipy.spatial import cKDTree
    p = np.random.default_rng(seed).random((k, 2)) * n
    t = cKDTree(p, boxsize=n)
    y, x = np.mgrid[0:n, 0:n] + 0.5
    return t.query(np.column_stack([x.ravel(), y.ravel()]), order)[0].reshape(n, n, order).astype(np.float32) * np.sqrt(k) / n


def utility():
    n = 512
    f = unit(fnoise(n, 3.0, 1))
    c = unit(cells(n, 90, 2, 1)[..., 0])
    b = unit(fnoise(n, 2.4, 3, 1, 120, (0.28, 1.6)))
    a = unit(fnoise(n, 0.6, 4, 24))
    save(f"{G}/noise.png", np.dstack([f, c, b, a]))
    # water: wind sea spectrum heading +X with cross chop
    r = np.random.default_rng(9)
    ky, kx = np.meshgrid(np.fft.fftfreq(n, 1 / n), np.fft.fftfreq(n, 1 / n), indexing="ij")
    k = np.hypot(kx, ky)
    k[0, 0] = 1
    ca = np.abs(kx / k)
    s = k ** -1.75 * np.exp(-(3.5 / k) ** 2) * np.exp(-(k / 70) ** 2) * (0.25 + 0.75 * ca ** 2)
    s[0, 0] = 0
    h = np.fft.ifft2(np.fft.fft2(r.standard_normal((n, n))) * s).real.astype(np.float32)
    h /= h.std()
    h = h + 0.18 * h ** 2
    save(f"{G}/waves_n.png", normal_from_height(h, 2.2))
    d = cells(n, 260, 14, 2) + 0
    wob = [(fnoise(n, 3, s_, 2, 40) - 0.5) * 46 for s_ in (15, 16)]
    y, x = np.mgrid[0:n, 0:n]
    ix, iy = (x + wob[0]).astype(int) % n, (y + wob[1]).astype(int) % n
    lace = np.clip(1 - (d[..., 1] - d[..., 0]) * 3.2, 0, 1)[iy, ix] ** 1.6
    fine = np.clip(1 - (lambda q: q[..., 1] - q[..., 0])(cells(n, 2600, 17, 2)) * 2.6, 0, 1)[iy, ix]
    m = unit(fnoise(n, 2.8, 18, 1, 30))
    save(f"{G}/foam.png", blur(np.clip(lace * (0.45 + 0.8 * m) + fine * 0.45 * m, 0, 1), 0.7))
    # caustics: push light through a wavy surface and count where it lands
    q = 4
    kk = k.copy()
    s = kk ** -2.2 * np.exp(-(4 / kk) ** 2) * (kk < 26)
    h = np.fft.ifft2(np.fft.fft2(r.standard_normal((n, n))) * s).real
    from scipy.ndimage import zoom
    h = np.tile(h, (3, 3))[n - 8:2 * n + 8, n - 8:2 * n + 8]
    gy, gx = np.gradient(h / h.std())
    big = lambda a: zoom(a, q, order=1)[8 * q:8 * q + n * q, 8 * q:8 * q + n * q]
    gx, gy = big(gx), big(gy)
    y, x = np.mgrid[0:n * q, 0:n * q] / q
    X, Y = (x - gx * 95) % n, (y - gy * 95) % n
    H = np.histogram2d(Y.ravel(), X.ravel(), n, [[0, n], [0, n]])[0].astype(np.float32) / q ** 2
    save(f"{G}/caustics.png", np.clip(blur(H, 1.1) / 6.5, 0, 1) ** 0.75)


def cliff():
    from lime import limestone
    limestone()


# Each list has its own file of sizes and mean colours.
SETS = {"ground": [grass, sand, beach, cliff, stone, scrub, utility], "ground_more": [sands, links, heather, needles, leaves, jungle, desert, lava, moss, rock_red, rock_grey, rock_black, snow]}
if __name__ == "__main__":
    sys.modules["ground_more"] = sys.modules["__main__"]
    want = sys.argv[1:]
    for k, fs in SETS.items():
        fs = [f for f in fs if not want or f.__name__ in want]
        p = f"{G}/{k}.json"
        INFO.clear()
        if os.path.exists(p):
            INFO.update(json.load(open(p)))
        for f in fs:
            f()
        if fs:
            json.dump(INFO, open(p, "w"), indent=1)
