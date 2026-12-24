# SPDX-License-Identifier: Apache-2.0
"""Makes the shared village textures from CC0 photos and drawn shapes. Usage: textures.py <src> <out>"""
import sys, math, json
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd

SRC, OUT = sys.argv[1].rstrip("/") + "/", sys.argv[2].rstrip("/") + "/"
rng = np.random.default_rng(7)

def load(n, size=None):
    im = Image.open(SRC + n).convert("RGB")
    return np.asarray(im.resize((size, size), Image.LANCZOS) if size else im).astype(np.float32) / 255
def save(a, n, q=88):
    Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(OUT + n, quality=q, **({"subsampling": 0} if n.endswith("jpg") else {}))
def hexc(h): return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255
def noise(n, cells, seed=0):
    """Tileable value noise, 0..1."""
    r = np.random.default_rng(seed); g = r.random((cells, cells)).astype(np.float32)
    z = nd.zoom(np.pad(g, 3, mode="wrap"), n / cells, order=3)
    o = int(3 * n / cells); return np.clip(z[o:o + n, o:o + n], 0, 1)
def fbm(n, c, seed=0, o=4): return sum(noise(n, c * 2 ** i, seed + i) * .5 ** i for i in range(o)) / sum(.5 ** i for i in range(o))
def normal(h, s, wrap=True):
    m = "wrap" if wrap else "nearest"
    dx, dy = nd.sobel(h, 1, mode=m) / 8 * s, nd.sobel(h, 0, mode=m) / 8 * s
    n = np.stack([-dx, dy, np.ones_like(h)], -1); return n / np.linalg.norm(n, axis=-1, keepdims=True) * .5 + .5

# stucco: neutral and bright, tinted by the material colour
p = load("Plaster001_1K-JPG_Color.jpg").mean(-1); p = p / p.mean()
q = load("PaintedPlaster017_1K-JPG_Color.jpg", 1024).mean(-1); q = q / nd.gaussian_filter(q, 60, mode="wrap")
s = np.clip(.93 * (1 + (p - 1) * .9) * (1 + (q - 1) * .8) * (.965 + .07 * fbm(1024, 3, 1)), 0, 1)
stucco = np.stack([s, s * .995, s * .985], -1)
sn = load("Plaster001_1K-JPG_NormalGL.jpg")

# barrel tiles: 16 columns by 10 rows per repeat, detail taken from a photo
N = 1024; CO, RO = 16, 10
yy, xx = np.mgrid[0:N, 0:N].astype(np.float32) / N
u = xx * CO; col = np.floor(u).astype(int) % CO; fu = u - np.floor(u)
off = np.random.default_rng(3).random(CO) * .22
v = (1 - yy) * RO + off[col]; row = np.floor(v).astype(int) % RO; fv = v - np.floor(v)
pal = np.stack([hexc(c) for c in ("dc7446", "d4683c", "e08250", "cb613a", "e08e5e", "d97248", "c45e3c", "dc9468", "d06a42", "db7c4c")])
tile = pal[np.random.default_rng(5).integers(0, len(pal), (RO, CO))[row, col]]
tone = (.92 + .14 * np.random.default_rng(6).random((RO, CO)))[row, col]
barrel = np.sqrt(np.clip(1 - ((fu - .5) / .5) ** 2, 0, 1))
clay = load("clay_roof_tiles_02_diff.jpg").mean(-1); clay = clay / nd.gaussian_filter(clay, 40, mode="wrap")
acg = load("RoofingTiles014A_1K-JPG_Color.jpg").mean(-1); acg = acg / nd.gaussian_filter(acg, 24, mode="wrap")
det = 1 + (np.clip(nd.gaussian_filter(clay, 1), .6, 1.5) - 1) * .16 + (acg - 1) * .35
gap = np.clip(barrel * 2.1, 0, 1) ** .7
lip = np.clip(fv / .10, 0, 1) ** .6                    # dark step under the tile above
lich = np.clip(fbm(N, 6, 20) * 2.6 - 1.55, 0, 1)[..., None]
shade = (.30 + .70 * gap) * (.50 + .50 * lip) * det * tone
roof = tile * shade[..., None]
roof = roof * (1 - lich * .35) + lich * .35 * np.array([.78, .70, .52]) * (shade[..., None])
rh = barrel * .55 + (1 - fv) * .16 + det * .03
roofn = normal(rh, 26)

save(stucco, "stucco_c.jpg", 85); save(sn, "stucco_n.jpg", 85)
save(np.clip(roof * 1.06, 0, 1), "roof_c.jpg", 86); save(roofn, "roof_n.jpg", 86)

def grade(a, gain, sat, tint=(1, 1, 1), gamma=1.0):
    a = np.clip(a, 0, 1) ** gamma; g = a.mean(-1, keepdims=True); return np.clip((g + (a - g) * sat) * gain * np.array(tint), 0, 1)
stones = {"stone": ("yellow_stone_wall", 1.22, 1.05, (1.02, 1, .96), .85), "rubble": ("stone_wall", 1.25, 1.1, (1.03, 1, .95), .85),
          "block": ("sandstone_blocks_05", 1.18, 1.1, (1.03, 1, .95), .82), "cobble": ("cobblestone_floor_08", 1.2, .9, (1.06, 1.02, .94), .85),
          "tilefloor": ("terracotta_floor_tiles", 1.7, .62, (1.0, .98, .92), .42)}
for k, (n, g, st, t, gm) in stones.items():
    save(grade(load(n + "_diff.jpg"), g, st, t, gm), k + "_c.jpg", 84); save(load(n + "_nor_gl.jpg"), k + "_n.jpg", 84)

# glazed dome tiles: fish-scale rows in blue, green and yellow
n = 512; yy, xx = np.mgrid[0:n, 0:n].astype(np.float32) / n
def scales(R, C):
    best = np.zeros((n, n), int) - 1; hh = np.zeros((n, n), np.float32); idc = np.zeros((n, n), int)
    for k in (-1, 0):                                   # each row hangs over the one below
        r = np.floor((1 - yy) * R).astype(int) + k
        cx = (xx * C + .5 * (r % 2)); c = np.floor(cx); fx = cx - c - .5
        d = (1 - yy) * R - r                            # distance above the row foot
        inside = (d >= .5 - np.sqrt(np.clip(.25 - fx ** 2, 0, 1))) & (d < 1.6)
        m = inside; best = np.where(m, r % R, best); idc = np.where(m, c.astype(int) % C, idc)
        edge = d - (.5 - np.sqrt(np.clip(.25 - fx ** 2, 0, 1))); hh = np.where(m, np.clip(edge * 6, 0, 1) * (1 - .3 * d), hh)
    return best, idc, hh
R, C = 16, 16
r, c, h = scales(R, C)
pat = np.where((r + 2 * np.abs((c % 8) - 4)) % 8 < 2, 0, np.where((r + 2 * np.abs((c % 8) - 4)) % 8 < 5, 1, 2))
dp = np.stack([hexc("f3c64a"), hexc("2f86b8"), hexc("3fae92")])
dome = dp[pat] * (.45 + .55 * h[..., None]) * (.88 + .2 * np.random.default_rng(1).random((R, C))[r % R, c % C][..., None])
save(dome, "dome_c.jpg", 88); save(normal(h, 5), "dome_n.jpg", 88)

# paint atlas: 1024 px, every cell has colour, height, roughness and metal
A = 1024; SS = 2
col = Image.new("RGB", (A * SS, A * SS), (200, 200, 200)); hgt = Image.new("L", col.size, 128); rgh = Image.new("L", col.size, 200); met = Image.new("L", col.size, 0)
D = [ImageDraw.Draw(i) for i in (col, hgt, rgh, met)]
cells = {}
def rect(x0, y0, x1, y1, c, h=None, r=None, m=None):
    b = (x0 * SS, y0 * SS, x1 * SS - 1, y1 * SS - 1)
    if x1 <= x0 or y1 <= y0: return
    for d, val in zip(D, (tuple(int(k * 255) for k in np.clip(c, 0, 1)) if c is not None else None, h, r, m)):
        if val is not None: d.rectangle(b, fill=val)
def cell(name, x, y, w, h, c, hh=128, r=200, m=0): cells[name] = [x, y, w, h]; rect(x, y, x + w, y + h, c, hh, r, m)
SHUT = {"green": "2f7a5c", "blue": "2a6aa6", "sage": "8fae8b", "brown": "8a5233", "white": "f1ece0", "teal": "2b9a9a", "wine": "9c3b3b", "sky": "86b4cf"}
for i, (k, c0) in enumerate(SHUT.items()):
    c0 = hexc(c0); x = i * 128; cell("shutter_" + k, x, 0, 128, 256, c0, 190, 130)
    for a, b in ((12, 122), (134, 244)):                # two louvred panels
        rect(x + 14, a, x + 114, b, c0 * .5, 90, 160)
        for j in range(11):
            y0 = a + 1 + j * 10; rect(x + 14, y0, x + 114, y0 + 3, c0 * 1.12, 170, 130); rect(x + 14, y0 + 3, x + 114, y0 + 7, c0 * .92, 140, 130)
DOOR = {"green": "2f6f57", "blue": "2c679c", "oak": "b27a45", "red": "a5462f"}
for i, (k, c0) in enumerate(DOOR.items()):
    c0 = hexc(c0); x = i * 128; cell("door_" + k, x, 256, 128, 256, c0, 150, 120)
    for px in (8, 68):
        for (a, b) in ((14, 84), (94, 164), (174, 244)):
            rect(x + px, 256 + a, x + px + 52, 256 + b, c0 * .55, 90, 140); rect(x + px + 4, 256 + a + 4, x + px + 52, 256 + b, c0 * 1.15, 120, 120)
            rect(x + px + 7, 256 + a + 7, x + px + 47, 256 + b - 5, c0 * .95, 165, 120)
    rect(x + 62, 256, x + 66, 512, c0 * .45, 60, 160); rect(x + 69, 256 + 126, x + 74, 256 + 142, hexc("d9b25a"), 230, 70, 230)
def glass(name, x, y, fr, nx, ny, rail=0):
    fr = hexc(fr); cell(name, x, y, 128, 256, fr, 170, 110)
    for i in range(nx):
        for j in range(ny):
            a, b = 10 + i * 108 / nx + 3, 10 + (i + 1) * 108 / nx - 3; t0, t1 = 10 + j * (236 - rail) / ny + 3, 10 + (j + 1) * (236 - rail) / ny - 3
            rect(int(x + a - 2), int(y + t0 - 2), int(x + b + 2), int(y + t1 + 2), fr * .55, 110, 140)
            for k in range(int(t0), int(t1)):           # sky reflection fades to the dark room
                f = k / 246; g = hexc("9cc3dd") * (1 - f) ** 1.6 + hexc("22333f") * (1 - (1 - f) ** 1.6)
                rect(int(x + a), y + k, int(x + b), y + k + 1, g, 70, 28)
    if rail: rect(x + 14, y + 256 - rail, x + 60, y + 244, fr * .85, 130, 130); rect(x + 68, y + 256 - rail, x + 114, y + 244, fr * .85, 130, 130)
glass("win_white", 512, 256, "f4efe4", 2, 3); glass("win_wood", 640, 256, "9a6a40", 2, 3); glass("french", 768, 256, "f4efe4", 2, 4, 60); glass("shop", 896, 256, "356b5a", 2, 2, 70)
plain = {"trim": ("f3ead8", 205, 0), "iron": ("2a2d31", 110, 160), "clay": ("c9693f", 200, 0), "woodl": ("b98a57", 180, 0), "woodd": ("7c5233", 180, 0), "brass": ("d8a94a", 70, 245), "grey": ("b9b4a8", 215, 0), "white": ("f7f4ec", 150, 0),
         }
for i, (k, (c0, r, m)) in enumerate(plain.items()): cell(k, i * 128, 512, 128, 128, hexc(c0), 128, r, m)
for k in ("woodl", "woodd"):
    x, y = cells[k][:2]
    for j in range(60): yy0 = int(rng.integers(0, 126)); rect(x, y + yy0, x + 128, y + yy0 + 1, hexc(plain[k][0]) * rng.uniform(.8, 1.1), int(rng.integers(110, 145)))
for i, (k, c0) in enumerate({"awn_red": "d8483c", "awn_blue": "2f74b5", "awn_green": "3c8f63", "awn_yellow": "f0b93a"}.items()):
    x = i * 128; cell(k, x, 640, 128, 128, hexc("fbf6ea"), 128, 215)
    for j in range(4): rect(x + j * 32, 640, x + j * 32 + 16, 768, hexc(c0), 128, 215)
for i, (k, c0) in enumerate({"linen": "fbf8f0", "cloth_sky": "8cc6e6", "cloth_coral": "f0836a", "cloth_yellow": "f6cf62"}.items()): cell(k, 512 + i * 128, 640, 128, 128, hexc(c0), 128, 225)
for i, k in enumerate(("bush", "bush_pink", "bush_red", "hedge")): cell(k, i * 128, 768, 128, 128, hexc("3c6b2c"), 90, 200)
def leaves(k, cols, nleaf, sz):
    x, y = cells[k][:2]
    for j in range(nleaf):
        a = rng.random() * 6.28; f = j / nleaf; s0 = sz * rng.uniform(.7, 1.2); cx, cy = x + rng.uniform(s0, 128 - s0), y + rng.uniform(s0, 128 - s0)
        c0 = hexc(cols[int(rng.integers(0, len(cols)))]) * (.55 + .55 * f)
        pts = [((cx + math.cos(a) * u0 * s0 - math.sin(a) * v0 * s0) * SS, (cy + math.sin(a) * u0 * s0 + math.cos(a) * v0 * s0) * SS) for u0, v0 in ((-1, 0), (-.3, .45), (.4, .4), (1, 0), (.4, -.4), (-.3, -.45))]
        D[0].polygon(pts, fill=tuple(int(q0 * 255) for q0 in np.clip(c0, 0, 1))); D[1].polygon(pts, fill=int(80 + 120 * f))
leaves("bush", ("5c9a3a", "6fae45", "4a8432", "86bd58"), 700, 6); leaves("hedge", ("3f7a34", "4d8c3c", "356b2e"), 900, 5)
leaves("bush_pink", ("e0408f", "ee5aa6", "c92f7c", "5c9a3a", "f07fbd"), 750, 6); leaves("bush_red", ("e23b32", "f0563f", "5c9a3a", "6fae45", "ff7d5e"), 750, 5)
for i, (k, c0, r) in enumerate((("red", "d23a30", 110), ("blue", "2b6cb0", 110), ("marble", "efece6", 80), ("dark", "3a3f45", 200))): cell(k, 512 + i * 128, 768, 128, 128, hexc(c0), 128, r)
cell("planks", 0, 896, 256, 128, hexc("a88a68"), 150, 200)
for j in range(8):
    c0 = hexc("b8997a") * rng.uniform(.82, 1.1); rect(0, 896 + j * 16 + 1, 256, 896 + j * 16 + 15, c0, 170, 190); rect(0, 896 + j * 16, 256, 896 + j * 16 + 1, c0 * .35, 40)
    for _ in range(14): t = int(rng.integers(2, 14)); a = int(rng.integers(0, 200)); rect(a, 896 + j * 16 + t, a + int(rng.integers(20, 56)), 897 + j * 16 + t, c0 * rng.uniform(.82, .95), 155)
cell("rose", 256, 896, 128, 128, hexc("efe6d2"), 180, 190); cell("clock", 384, 896, 128, 128, hexc("f8f5ea"), 150, 120)
def disc(i, cx, cy, r, f): D[i].ellipse([(cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS], fill=f)
rgb = lambda h: tuple(int(k * 255) for k in hexc(h))
disc(0, 320, 960, 58, rgb("cdbf9f")); disc(0, 320, 960, 54, rgb("efe6d2"))
for j in range(12):
    a = j * math.pi / 6; cx, cy = 320 + 36 * math.cos(a), 960 + 36 * math.sin(a); c0 = ("2f6fae", "c8453b", "e9b23c", "3b8f66")[j % 4]
    disc(0, cx, cy, 9.4, rgb("8d7f66")); disc(0, cx, cy, 8, rgb(c0)); disc(1, cx, cy, 8, 80); disc(2, cx, cy, 8, 40)
disc(0, 320, 960, 17, rgb("8d7f66")); disc(0, 320, 960, 15, rgb("2f6fae")); disc(1, 320, 960, 15, 80); disc(0, 320, 960, 7, rgb("e9b23c"))
disc(0, 448, 960, 61, rgb("6d4f33")); disc(0, 448, 960, 55, rgb("f8f5ea"))
for j in range(12):
    a = j * math.pi / 6; D[0].line([((448 + r0 * math.cos(a)) * SS, (960 + r0 * math.sin(a)) * SS) for r0 in (44, 52)], fill=rgb("2a2d31"), width=4 * SS)
for a, l, w0 in ((-1.05, 28, 6), (-2.3, 42, 4)): D[0].line([(448 * SS, 960 * SS), ((448 + l * math.cos(a)) * SS, (960 + l * math.sin(a)) * SS)], fill=rgb("2a2d31"), width=w0 * SS)
for i, (k, c0, r) in enumerate((("sand", "ecd9ae", 230), ("navy", "24406e", 170), ("coral", "f0705a", 170), ("bronze", "8a6a3a", 90))): cell(k, 512 + i * 128, 896, 128, 128, hexc(c0), 128, r, 220 if k == "bronze" else 0)
col, hgt, rgh, met = (np.asarray(i.resize((A, A), Image.LANCZOS)).astype(np.float32) / 255 for i in (col, hgt, rgh, met))
grime = (.93 + .12 * fbm(A, 8, 40))[..., None]; col = col * grime
save(col, "paint_c.jpg", 90); save(normal(hgt + .02 * fbm(A, 64, 9, 2), 9, False), "paint_n.jpg", 88)
save(np.stack([np.ones_like(rgh), np.clip(rgh * (.95 + .1 * fbm(A, 16, 50)), 0, 1), met], -1), "paint_r.jpg", 88)

# foliage sprays with alpha: 4 by 2 cells of 256 px
W, H, S = 1024, 512, 3
fc = Image.new("RGBA", (W * S, H * S), (0, 0, 0, 0)); fd = ImageDraw.Draw(fc); sprays = {}
def blade(cx, cy, a, L, w, c0, vein=True, tip=1.0):
    ca, sa = math.cos(a), math.sin(a); f = lambda u0, v0: ((cx + ca * u0 * L - sa * v0 * w) * S, (cy + sa * u0 * L + ca * v0 * w) * S)
    up = [f(t, math.sin(math.pi * t ** .8) * .5) for t in np.linspace(0, 1, 9)]; dn = [f(t, -math.sin(math.pi * t ** .8) * .5) for t in np.linspace(1, 0, 9)]
    c1 = tuple(int(255 * k) for k in np.clip(c0, 0, 1)) + (255,); c2 = tuple(int(255 * k) for k in np.clip(c0 * .82, 0, 1)) + (255,)
    fd.polygon(up + dn, fill=c1); fd.polygon(up + [f(1, 0), f(0, 0)], fill=c2)
    if vein: fd.line([f(.05, 0), f(.92, 0)], fill=tuple(int(255 * k) for k in np.clip(c0 * 1.25 + .05, 0, 1)) + (255,), width=S)
def flower(cx, cy, r, c0, n=5, eye="fff3b0"):
    a0 = rng.random() * 6.28
    for j in range(n):
        a = a0 + j * 6.283 / n; x, y = cx + math.cos(a) * r * .55, cy + math.sin(a) * r * .55; k = rng.uniform(.88, 1.1)
        fd.ellipse([(x - r * .52) * S, (y - r * .52) * S, (x + r * .52) * S, (y + r * .52) * S], fill=tuple(int(255 * q0) for q0 in np.clip(c0 * k, 0, 1)) + (255,))
    fd.ellipse([(cx - r * .2) * S, (cy - r * .2) * S, (cx + r * .2) * S, (cy + r * .2) * S], fill=rgb(eye) + (255,))
def spray(name, i, nl, lcols, L, w, nf, fcols, fr, fn=5, eye="fff3b0", hang=False):
    x0, y0 = i % 4 * 256, i // 4 * 256; sprays[name] = [x0, y0, 256, 256]; cx, cy = x0 + 128, y0 + 128
    items = [("l", j / nl) for j in range(nl)] + [("f", .35 + .65 * j / max(nf, 1)) for j in range(nf)]; items.sort(key=lambda t: t[1])
    for kind, f in items:
        a = rng.random() * 6.283; r = math.sqrt(rng.random()) * (100 if kind == "f" else 92); x, y = cx + math.cos(a) * r, cy + math.sin(a) * r * (1 if not hang else 1.05)
        if hang and abs(x - cx) > 70 * (1 - (y - y0) / 300): x = cx + (x - cx) * .45
        lit = .5 + .55 * f + .10 * (1 - (y - y0) / 256)
        if kind == "l": blade(x, y, a + rng.uniform(-.7, .7), L * rng.uniform(.7, 1.1) * (1 if r < 70 else .8), w * rng.uniform(.8, 1.1), hexc(lcols[int(rng.integers(0, len(lcols)))]) * lit)
        else: flower(x, y, fr * rng.uniform(.75, 1.15), hexc(fcols[int(rng.integers(0, len(fcols)))]) * (.72 + .33 * f), fn, eye)
G = ("5f9e3c", "78b84c", "4c8a34", "8cc660")
spray("bougain", 0, 60, G, 30, 17, 95, ("e23a92", "f05aa8", "c82a80", "f888c4"), 12, 3)
spray("geranium", 1, 85, G, 32, 26, 60, ("e8362c", "f5503c", "ff7a5a"), 11)
spray("vine", 2, 120, ("6aa83c", "86c04e", "548f30", "a2d066"), 42, 34, 0, ("ffffff",), 1)
spray("wisteria", 3, 34, G, 30, 15, 130, ("8f78d8", "a892ea", "c0b0f4", "7a62c4"), 9, 4, "e9e2ff", True)
spray("white", 4, 90, G, 30, 18, 50, ("fffdf5", "fff6e0"), 12, 5, "f5c542")
spray("shrub", 5, 170, ("4d8f38", "63a646", "3f7a30", "7cb858"), 32, 15, 0, ("ffffff",), 1)
spray("lemon", 6, 130, ("3f8436", "57993f", "6cae4c"), 38, 17, 15, ("ffd83a", "ffe25e"), 15, 6, "ffe25e")
spray("cypress", 7, 230, ("2f6a3c", "3f7f48", "285a36"), 26, 8, 0, ("ffffff",), 1)
fc = np.asarray(fc.resize((W, H), Image.LANCZOS)).astype(np.float32) / 255; al = fc[..., 3]
idx = nd.distance_transform_edt(al < .5, return_distances=False, return_indices=True); fc[..., :3] = fc[idx[0], idx[1], :3]   # bleed colour under the cut-out
Image.fromarray((np.dstack([fc[..., :3], np.clip((al - .25) * 1.8, 0, 1)]) * 255 + .5).astype(np.uint8)).save(OUT + "leaf_c.png", optimize=True)

# far atlas: paint in the top left quarter, then twelve 512 px cells
B = np.zeros((2048, 2048, 3), np.float32); BN = np.zeros_like(B) + np.array([.5, .5, 1]); BR = np.zeros_like(B) + np.array([1, .9, 0])
def small(a, s): return np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).resize((s, s), Image.LANCZOS)).astype(np.float32) / 255
def rd(n): return np.asarray(Image.open(OUT + n)).astype(np.float32) / 255
B[:A, :A] = rd("paint_c.jpg"); BN[:A, :A] = rd("paint_n.jpg"); BR[:A, :A] = rd("paint_r.jpg")
STUCCO = json.load(open(__file__.rsplit("/", 1)[0] + "/colours.json")); far = {}
slots = [(x, y) for y in (0, 512, 1024, 1536) for x in (0, 512, 1024, 1536) if not (x < 1024 and y < 1024)]
names = ["stucco:" + k for k in list(STUCCO)[:7]] + ["hill", "roof", "dome", "stone", "rubble"]
for (x, y), k in zip(slots, names):
    far[k] = [x, y, 512, 512]
    if k.startswith("stucco"): B[y:y + 512, x:x + 512] = small(stucco, 512) * hexc(STUCCO[k[7:]]); BN[y:y + 512, x:x + 512] = small(sn, 512)
    elif k == "hill":                                   # scrub, dry grass and pale rock
        r2 = small(rd("rubble_c.jpg"), 512); g0 = fbm(512, 5, 70); g1 = fbm(512, 22, 80, 3); dry = np.array([.66, .62, .36]); c = hexc("4f8a3a") * (.55 + .8 * g1[..., None]); c = c * (1 - np.clip(g0 * 3 - 1.5, 0, 1)[..., None]) + dry * (.75 + .4 * g1[..., None]) * np.clip(g0 * 3 - 1.5, 0, 1)[..., None]
        lum = nd.gaussian_filter(r2.mean(-1), 2, mode="wrap")[..., None]; m = np.clip((fbm(512, 4, 90) - .60) * 9, 0, 1)[..., None]; c = c * (1 - m) + np.array([.86, .80, .68]) * (.35 + .8 * lum) * m; hh = g1 * .4
        for j in range(420):                            # round bushes with a light top and a shadow
            cx, cy, r = rng.integers(0, 512), rng.integers(0, 512), rng.uniform(5, 15); yy, xx = np.mgrid[-22:23, -22:23]; d = np.hypot(xx, yy) / r * (1 + .25 * np.sin(np.arctan2(yy, xx) * 5 + j)); iy, ix = (yy + cy) % 512, (xx + cx) % 512; sh = np.hypot(xx - 3, yy - 4) / r; c[iy, ix] = np.where((sh < 1.05)[..., None], c[iy, ix] * .72, c[iy, ix]); tone = hexc(("3d7a34", "4f9140", "2f6630", "6a9c48", "7d9a52")[j % 5]) * (1.18 - .55 * np.clip(d, 0, 1) + .22 * (-yy - xx) / 22)[..., None]; c[iy, ix] = np.where((d < 1)[..., None], tone * (.8 + .4 * g1[iy, ix][..., None]), c[iy, ix]); hh[iy, ix] = np.where(d < 1, np.maximum(hh[iy, ix], 1 - d ** 2), hh[iy, ix])
        B[y:y + 512, x:x + 512] = np.clip(c, 0, 1); BN[y:y + 512, x:x + 512] = normal(nd.gaussian_filter(hh, 1.2, mode="wrap"), 5)
    elif k == "roof": B[y:y + 512, x:x + 512] = small(roof * 1.06, 512); BN[y:y + 512, x:x + 512] = small(roofn, 512)
    else: B[y:y + 512, x:x + 512] = small(rd(k + "_c.jpg"), 512); BN[y:y + 512, x:x + 512] = small(rd(k + "_n.jpg"), 512)
save(B, "far_c.jpg", 86); save(small(BN, 1024), "far_n.jpg", 84); save(small(BR, 1024), "far_r.jpg", 84)
json.dump({"paint": cells, "leaf": sprays, "far": far}, open(OUT + "atlas.json", "w"))
# half-size copies for the single-piece files
for f in ("stucco_c", "stucco_n", "roof_c", "roof_n", "stone_c", "stone_n", "rubble_c", "rubble_n", "block_c", "block_n", "cobble_c", "cobble_n", "tilefloor_c", "tilefloor_n"):
    Image.open(OUT + f + ".jpg").resize((512, 512), Image.LANCZOS).save(OUT + f + "_s.jpg", quality=84)
