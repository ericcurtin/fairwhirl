# SPDX-License-Identifier: Apache-2.0
"""Makes the shared pictures of the country buildings from CC0 photos and drawn shapes. Usage: textures.py <src> <out>"""
import sys, math, json
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd

SRC, OUT = sys.argv[1].rstrip("/") + "/", sys.argv[2].rstrip("/") + "/"
rng = np.random.default_rng(11)

def load(n, size=None):
    im = Image.open(SRC + n).convert("RGB")
    return np.asarray(im.resize((size, size), Image.LANCZOS) if size else im).astype(np.float32) / 255
def save(a, n, q=86): Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(OUT + n, quality=q, subsampling=0)
def hexc(h): return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255
def noise(n, cells, seed=0):
    r = np.random.default_rng(seed); g = r.random((cells, cells)).astype(np.float32); z = nd.zoom(np.pad(g, 3, mode="wrap"), n / cells, order=3); o = int(3 * n / cells); return np.clip(z[o:o + n, o:o + n], 0, 1)
def fbm(n, c, seed=0, o=4): return sum(noise(n, c * 2 ** i, seed + i) * .5 ** i for i in range(o)) / sum(.5 ** i for i in range(o))
def normal(h, s, wrap=True):
    m = "wrap" if wrap else "nearest"; dx, dy = nd.sobel(h, 1, mode=m) / 8 * s, nd.sobel(h, 0, mode=m) / 8 * s
    n = np.stack([-dx, dy, np.ones_like(h)], -1); return n / np.linalg.norm(n, axis=-1, keepdims=True) * .5 + .5
def grade(a, gain, sat, tint=(1, 1, 1), gamma=1.0):
    a = np.clip(a, 0, 1) ** gamma; g = a.mean(-1, keepdims=True); return np.clip((g + (a - g) * sat) * gain * np.array(tint), 0, 1)
def half(a): return a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2, -1).mean((1, 3)).squeeze()

# ---------- photos ----------
def photo(name, src, gain, sat, tint, gamma):
    save(half(grade(load(src + "_diff.jpg"), gain, sat, tint, gamma)), name + "_c.jpg"); save(half(load(src + "_nor_gl.jpg")), name + "_n.jpg")
photo("fieldstone", "castle_wall_varriation", 1.36, 1.0, (1.03, 1.0, .96), .80)
photo("redbrick", "church_bricks_03", 1.42, 1.18, (1.07, .96, .90), .92)
photo("planking", "weathered_brown_planks", 1.55, .55, (1.02, 1.0, .97), .72)

# ---------- roofs and boards, drawn ----------
N = 1024; yy, xx = np.mgrid[0:N, 0:N].astype(np.float32) / N
def courses(R, C, pal, seed, gap, ragged, grain, jitter=.0):
    """Overlapping flat pieces in rows: colour and height."""
    r = np.random.default_rng(seed); v = (1 - yy) * R; row = np.floor(v).astype(int) % R
    # every row has its own cuts, so widths vary
    cuts = np.sort((np.arange(C) + r.uniform(-jitter, jitter, (R, C))) / C + (np.arange(R)[:, None] % 2) * .5 / C + r.uniform(-.1, .1, (R, 1)) / C, axis=1)
    col = np.zeros((N, N), int); fu = np.zeros((N, N), np.float32)
    x = xx[0]
    for i in range(R):
        q = np.concatenate([cuts[i] - 1, cuts[i], cuts[i] + 1]); k = np.searchsorted(q, x, side="right") - 1; m = row[:, 0] == i; col[m] = k % C; d = np.minimum(x - q[k], q[k + 1] - x) * C; fu[m] = d
    drop = r.uniform(0, ragged, (R, C)); fv = v - np.floor(v)
    tone = r.uniform(.84, 1.12, (R, C))[row, col]; c = np.stack([hexc(p) for p in pal])[r.integers(0, len(pal), (R, C))[row, col]]
    side = np.clip(fu / gap, 0, 1); foot = np.clip((fv - drop[row, col]) / .10, 0, 1); lift = r.uniform(-.5, .5, (R, C))[row, col] * (xx * C % 1 - .5) * .25
    shade = (.42 + .58 * side ** .7) * (.42 + .58 * foot ** .6) * tone * (1 + (grain - 1) * .8); h = (1 - fv) * .55 * foot + side * .22 + lift + grain * .10
    return c * shade[..., None], h
stretch = lambda a, b, s: nd.gaussian_filter(np.random.default_rng(s).random((N, N)).astype(np.float32), (a, b), mode="wrap")
def even(a): return 1 + (a - a.mean()) / a.std() * .07
moss = np.clip(fbm(N, 5, 33) * 3.0 - 1.95, 0, 1)[..., None]
c, h = courses(18, 14, ("6f7c88", "7c8893", "66727f", "8a949c", "747f86", "828a90"), 3, .05, .02, even(stretch(1.6, 1.6, 1)), .06)
c = c * (.93 + .14 * fbm(N, 4, 2)[..., None]); c = c * (1 - moss * .45) + np.array([.62, .62, .44]) * moss * .45 * (c.mean(-1, keepdims=True) * 1.9)
save(half(c * 1.12), "greyslate_c.jpg"); save(half(normal(h, 22)), "greyslate_n.jpg")
c, h = courses(14, 26, ("d6cfc4", "c8bfb2", "e2dccf", "bdb3a6", "cfc5b4", "d9d3c8"), 5, .10, .10, even(stretch(26, 1.1, 4)), .28)      # neutral: tinted by the material
save(half(c), "shakes_c.jpg"); save(half(normal(h, 22)), "shakes_n.jpg")

n = 512; Y, X = np.mgrid[0:n, 0:n].astype(np.float32) / n
def boards(K, lap, seed):
    """K painted boards across the picture, neutral. lap: shadow under the board above."""
    r = np.random.default_rng(seed); f = (1 - Y) * K; k = np.floor(f).astype(int) % K; f = f - np.floor(f); g = nd.gaussian_filter(r.random((n, n)).astype(np.float32), (.8, 22), mode="wrap"); g = even(g); tone = r.uniform(.95, 1.03, K)[k]
    if lap: s = .40 + .60 * np.clip(f / .10, 0, 1) ** .7; top = np.clip((1 - f) / .05, 0, 1) * .10 + .90; h = (1 - f) * .8 * np.clip(f / .06, 0, 1)
    else: e = np.minimum(f, 1 - f); s = .32 + .68 * np.clip(e / .05, 0, 1); top = 1; h = np.clip(e / .06, 0, 1) * .5
    seam = np.zeros((n, n), np.float32)
    for i in range(K):
        x0 = r.integers(0, n); seam[(k == i) & (np.abs((X * n - x0 + n / 2) % n - n / 2) < 1.2)] = 1
    return np.clip(.95 * s * top * tone * (1 + (g - 1) * .55) * (1 - seam * .35), 0, 1), h + g * .05 - seam * .2
a, h = boards(8, True, 8); w = .93 + .10 * fbm(n, 4, 60); save(np.repeat((a * w)[..., None], 3, 2) * [1, .995, .985], "clapboard_c.jpg"); save(normal(h, 9), "clapboard_n.jpg")
a, h = boards(8, False, 9); g = fbm(n, 6, 61); a = a * (.80 + .30 * g); save(np.rot90(np.repeat(a[..., None], 3, 2) * [1, .99, .97]), "upright_c.jpg"); save(normal(np.rot90(h), 9), "upright_n.jpg")
# rust: old sea-green paint that lets go in patches, streaks below
m = load("rusty_metal_02_diff.jpg", 512); lum = m.mean(-1); k = np.clip((m[..., 0] - m[..., 2]) * 1.9, 0, 1); big = fbm(n, 3, 70); k = np.clip(k * .6 + np.clip(big * 3 - 1.42, 0, 1), 0, 1); st = nd.gaussian_filter1d(k, 26, axis=0, mode="wrap"); k = np.clip(np.maximum(k, st * .75), 0, 1)[..., None]
det = (.75 + .5 * fbm(n, 24, 72, 3))[..., None]; paint = hexc("6f9c98") * (.86 + .22 * lum[..., None]); r0 = hexc("84503a") * (1 - big[..., None]) + hexc("56362c") * big[..., None]; c = paint * (1 - k) + r0 * 1.12 * k; c = c * det * 1.08
for i in range(4): c[i * 128:i * 128 + 3] *= .55
for i in range(3): c[:, i * 170:i * 170 + 3] *= .62
save(c, "rustplate_c.jpg"); hh = k[..., 0] * .3 + det[..., 0] * .3
for i in range(4): hh[i * 128:i * 128 + 4] -= .5
save(normal(hh, 6), "rustplate_n.jpg")

# ---------- atlas: 1024 px, colour, height, roughness and metal ----------
A = 1024; SS = 2; col = Image.new("RGB", (A * SS, A * SS), (200, 200, 200)); hgt = Image.new("L", col.size, 128); rgh = Image.new("L", col.size, 200); met = Image.new("L", col.size, 0); D = [ImageDraw.Draw(i) for i in (col, hgt, rgh, met)]; cells = {}
def rgb(c): return tuple(int(k * 255) for k in np.clip(hexc(c) if isinstance(c, str) else c, 0, 1))
def put(shape, pts, c=None, h=None, r=None, m=None, **k):
    for d, val in zip(D, (None if c is None else rgb(c), h, r, m)):
        if val is not None: getattr(d, shape)([(x * SS, y * SS) for x, y in pts], fill=val, **k)
def rect(x0, y0, x1, y1, c=None, h=None, r=None, m=None):
    if x1 <= x0 or y1 <= y0: return
    for d, val in zip(D, (None if c is None else rgb(c), h, r, m)):
        if val is not None: d.rectangle((x0 * SS, y0 * SS, x1 * SS - 1, y1 * SS - 1), fill=val)
def disc(cx, cy, r, c=None, h=None, q=None, m=None):
    for d, val in zip(D, (None if c is None else rgb(c), h, q, m)):
        if val is not None: d.ellipse([(cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS], fill=val)
def cell(name, x, y, w, h, c, hh=128, r=200, m=0): cells[name] = [x, y, w, h]; rect(x, y, x + w, y + h, c, hh, r, m)
def pane(x0, y0, x1, y1, top, bot, warm=False):
    """Glass with the sky above and the dark room below."""
    a, b = (hexc("a9cbe0"), hexc("1f2d38")) if not warm else (hexc("ffd98c"), hexc("a8612c"))
    for k in range(int(y0), int(y1)): f = (k - top) / max(bot - top, 1); q = (1 - f) ** 1.5; rect(x0, k, x1, k + 1, a * q + b * (1 - q), 70, 25 if not warm else 90)
def window(name, x, y, w, h, fr, nx, ny, bar=3, edge=9, meet=True, warm=False, head=None):
    f = hexc(fr); cell(name, x, y, w, h, f, 175, 110); W, H = w - 2 * edge, h - 2 * edge
    for i in range(nx):
        for j in range(ny):
            a, b = x + edge + W * i / nx + bar / 2, x + edge + W * (i + 1) / nx - bar / 2; t0, t1 = y + edge + H * j / ny + bar / 2, y + edge + H * (j + 1) / ny - bar / 2
            if meet and j == ny // 2: t0 += 4
            rect(a - 1, t0 - 1, b + 1, t1 + 1, f * .5, 100, 150); pane(a, t0, b, t1, y, y + h, warm)
window("sash", 0, 0, 128, 256, "f6f2e8", 3, 4); window("sash_dark", 128, 0, 128, 256, "2f4b45", 3, 4); window("casement", 256, 0, 128, 256, "f6f2e8", 2, 3, 6, 9, False); window("wide", 384, 0, 256, 256, "f6f2e8", 4, 2, 7, 10, False); window("warm", 640, 0, 128, 256, "5a3c26", 2, 3, 5, 9, False, True); window("mill", 768, 0, 128, 256, "3b4a50", 3, 5, 2, 5, False)
cell("leaded", 896, 0, 128, 256, "3a3f45", 150, 120)                 # church glass: small coloured quarries in lead
for j in range(-2, 34):
    for i in range(-1, 10):
        cx, cy = 896 + i * 14 + 7 * (j % 2), j * 8; q = [(cx, cy - 7), (cx + 6, cy), (cx, cy + 7), (cx - 6, cy)]; q = [(min(max(a, 900), 1020), min(max(b, 4), 252)) for a, b in q]; put("polygon", q, hexc(("9fc4d4", "7fb0c8", "b8d2d6", "d6b45a", "8fb89a", "b9615a", "4f7fae")[int(rng.integers(0, 7)) if (i + j) % 3 == 0 else int(rng.integers(0, 3))]) * (1.08 - .55 * cy / 256), 70, 40)
def panels(name, x, y, fr, rows, w=128, h=256, two=False, glazed=False, knob=True):
    f = hexc(fr); cell(name, x, y, w, h, f, 160, 115); cols_ = 2
    for i in range(cols_):
        for (a, b) in rows:
            x0, x1 = x + 12 + i * 56, x + 12 + i * 56 + 48; rect(x0, y + a, x1, y + b, f * .52, 95, 140)
            if glazed and a < 110: pane(x0 + 2, y + a + 2, x1 - 2, y + b - 2, y, y + 200)
            else: rect(x0 + 3, y + a + 3, x1, y + b, f * 1.2, 125, 115); rect(x0 + 6, y + a + 6, x1 - 4, y + b - 4, f * .97, 170, 115)
    if two: rect(x + 62, y, x + 66, y + h, f * .4, 60, 160)
    if knob: disc(x + (72 if two else 114), y + 138, 4, "e0b95c", 235, 60, 230)
panels("door_navy", 0, 256, "24406a", ((12, 100), (112, 176), (188, 246))); panels("door_green", 128, 256, "2c5a48", ((12, 100), (112, 176), (188, 246))); panels("door_red", 256, 256, "a93a2f", ((12, 100), (112, 176), (188, 246))); panels("door_glazed", 384, 256, "f1ecdf", ((12, 74), (80, 142), (156, 246)), two=True, glazed=True); panels("door_glazed_dark", 512, 256, "2f4b45", ((12, 74), (80, 142), (156, 246)), two=True, glazed=True)
def planks(name, x, y, w, h, fr, n, iron=True, brace=None, gap=2):
    f = hexc(fr); cell(name, x, y, w, h, f, 150, 170)
    for i in range(n):
        a, b = x + w * i / n, x + w * (i + 1) / n; q = f * rng.uniform(.86, 1.1); rect(a, y, b, y + h, q, 160, 170)
        for _ in range(9): u = rng.uniform(a + 1, b - 1); v = rng.uniform(y, y + h * .7); rect(u, v, u + 1, v + h * rng.uniform(.1, .3), q * rng.uniform(.8, .93), 145)
        rect(a, y, a + gap, y + h, f * .38, 60, 200)
    if brace:
        c = hexc(brace); t = w * .055
        for a in (0, 1): rect(x + a * (w - t), y, x + a * (w - t) + t, y + h, c, 205, 150); rect(x, y + a * (h - t), x + w, y + a * (h - t) + t, c, 205, 150)
        rect(x, y + h * .42, x + w, y + h * .42 + t, c, 205, 150)
        for y0, y1 in ((y + t, y + h * .42), (y + h * .42 + t, y + h - t)):
            for p, q in (((x + t, y0), (x + w - t, y1)), ((x + w - t, y0), (x + t, y1))): 
                for d, val in zip(D, (rgb(c), 205, 150)): d.line([(p[0] * SS, p[1] * SS), (q[0] * SS, q[1] * SS)], fill=val, width=int(t * SS * .9))
    if iron:
        for v in (.16, .80): rect(x + 3, y + h * v, x + w * .72, y + h * v + 6, "23262b", 220, 110, 120); disc(x + w * .72, y + h * v + 3, 6, "23262b", 220, 110, 120)
        disc(x + w - 16, y + h * .53, 7, "23262b", 225, 100, 140); disc(x + w - 16, y + h * .53, 3.6, fr, 150, 170)
planks("plank_blue", 640, 256, 128, 256, "3c78a4", 5); planks("plank_oak", 768, 256, 128, 256, "8d6239", 6); planks("plank_green", 896, 256, 128, 256, "476f56", 5)
planks("barn_door", 0, 512, 256, 256, "a5342b", 12, False, "f3efe4"); planks("stable_door", 256, 512, 128, 128, "5d7f4e", 6, False)
# grain, plain colours and small patterns
def grain(name, x, y, w, h, c, r=180, k=90, along="x"):
    cell(name, x, y, w, h, c, 140, r); f = hexc(c)
    for _ in range(k):
        L = rng.uniform(.2, .8); s = rng.uniform(.74, 1.12)
        if along == "x": a = x + rng.uniform(0, w * (1 - L)); b = y + rng.uniform(0, h - 1); rect(a, b, a + w * L, b + 1, f * s, int(rng.integers(110, 165)))
grain("timber", 384, 512, 128, 128, "b98c5c"); grain("darkwood", 512, 512, 128, 128, "6d4a30"); grain("greywood", 640, 512, 128, 128, "a39c90"); grain("tarred", 768, 512, 128, 128, "3b3532", 150); grain("bark", 896, 512, 128, 128, "7a5b40", 220, 150)
cell("endgrain", 256, 640, 128, 128, "b88a56", 140, 200)
for j in range(11): disc(320, 704, 60 - j * 5.4, hexc("c99c66") * (.82 if j % 2 else 1.0), 150 - j % 2 * 30)
cell("clock", 384, 640, 128, 128, "f6f2e4", 150, 110); disc(448, 704, 61, "23262b", 200); disc(448, 704, 55, "f8f5ea", 150)
for j in range(12): a = j * math.pi / 6; D[0].line([((448 + q * math.cos(a)) * SS, (704 + q * math.sin(a)) * SS) for q in (40 if j % 3 == 0 else 45, 52)], fill=rgb("23262b"), width=(6 if j % 3 == 0 else 3) * SS)
for a, l, w0 in ((-2.2, 27, 6), (-.45, 41, 4)): D[0].line([(448 * SS, 704 * SS), ((448 + l * math.cos(a)) * SS, (704 + l * math.sin(a)) * SS)], fill=rgb("23262b"), width=w0 * SS)
cell("straw", 512, 640, 128, 128, "dcb95e", 130, 230)
for _ in range(900): a, b = rng.uniform(514, 636), rng.uniform(642, 764); t = rng.uniform(-.5, .5) + (math.pi / 2 if rng.random() < .25 else 0); L = rng.uniform(6, 20); q = [(min(max(a + s * L * math.cos(t) / 2, 513), 639), min(max(b + s * L * math.sin(t) / 2, 641), 767)) for s in (-1, 1)]; v = rng.uniform(.62, 1.15); D[0].line([(u * SS, w * SS) for u, w in q], fill=rgb(hexc("dcb95e") * v), width=2 * SS); D[1].line([(u * SS, w * SS) for u, w in q], fill=int(110 * v + 30), width=2 * SS)
cell("net", 640, 640, 128, 128, "4b6f66", 90, 220)
for j in range(17):
    for s in (0, 1): p = [(640, 640 + j * 8), (768, 640 + j * 8)] if s else [(640 + j * 8, 640), (640 + j * 8, 768)]; D[0].line([(u * SS, w * SS) for u, w in p], fill=rgb("8fb5a4"), width=2); D[1].line([(u * SS, w * SS) for u, w in p], fill=190, width=2)
cell("stripes", 768, 640, 128, 128, "f6f2e8", 128, 170)
for j in range(4): rect(768, 640 + j * 32, 896, 656 + j * 32, "c8392f", 128, 170)
cell("tartan", 896, 640, 128, 128, "2d5a4a", 128, 220)
for j in range(4):
    for t, w0, c0 in ((4, 7, "24406a"), (14, 2, "d9b24a"), (22, 5, "24406a")): rect(896, 640 + j * 32 + t, 1024, 640 + j * 32 + t + w0, c0); 
for j in range(4): rect(896 + j * 32 + 26, 640, 896 + j * 32 + 28, 768, "d9b24a"); rect(896 + j * 32 + 6, 640, 896 + j * 32 + 12, 768, "24406a")
PLAIN = {"white": ("f7f4ec", 120, 0), "cream": ("f3e7c6", 140, 0), "stone": ("d9d0bd", 215, 0), "greystone": ("a9a89f", 220, 0), "darkstone": ("77776f", 220, 0), "black": ("202327", 110, 60), "iron": ("30343a", 120, 170), "lead": ("8d979f", 140, 90),
         "zinc": ("b7bec3", 95, 200), "brass": ("dcae50", 70, 245), "verdigris": ("6fb3a0", 160, 40), "red": ("c8392f", 120, 0), "maroon": ("7e2f2c", 130, 0), "navy": ("24406a", 120, 0), "blue": ("3f7fb5", 125, 0), "sky": ("9cc4d8", 140, 0),
         "green": ("2c5a48", 120, 0), "sage": ("8fa884", 150, 0), "yellow": ("efbd45", 130, 0), "orange": ("e07a2c", 140, 0), "tan": ("cfa978", 190, 0), "terracotta": ("c56a44", 205, 0), "rope": ("d2bb8a", 225, 0), "rust": ("8c4526", 225, 30),
         "glass": ("20303b", 25, 60), "lamp": ("ffe2a0", 60, 0), "ember": ("d2572a", 200, 0), "soil": ("5b4634", 235, 0), "coal": ("2c2a29", 215, 0), "linen": ("f4eee0", 225, 0), "gravel": ("cfc4ae", 230, 0), "moss": ("7d9150", 235, 0)}
for i, (k, (c0, r, m)) in enumerate(PLAIN.items()): cell(k, i % 16 * 64, 768 + i // 16 * 64, 64, 64, c0, 128, r, m)
# flowers and hedges in a box or a bed
def leaves(k, x, y, w, h, base, cols, n_, sz):
    cell(k, x, y, w, h, base, 90, 210)
    for j in range(n_):
        a = rng.random() * 6.28; f = j / n_; s0 = sz * rng.uniform(.7, 1.2); cx, cy = x + rng.uniform(s0, w - s0), y + rng.uniform(s0, h - s0); c0 = hexc(cols[int(rng.integers(0, len(cols)))]) * (.55 + .55 * f)
        put("polygon", [(cx + math.cos(a) * u * s0 - math.sin(a) * v * s0, cy + math.sin(a) * u * s0 + math.cos(a) * v * s0) for u, v in ((-1, 0), (-.3, .45), (.4, .4), (1, 0), (.4, -.4), (-.3, -.45))], c0, int(80 + 120 * f))
G = ("5c8f3c", "6fa548", "4a7c34", "86b45a")
leaves("bed_mixed", 0, 896, 128, 128, "3c6b2c", G + ("f0b93a", "e2574a", "f3ecdc", "a77bd0"), 700, 5); leaves("bed_rose", 128, 896, 128, 128, "3c6b2c", G + ("e88ba4", "f6d7dc", "c93f5e"), 700, 5); leaves("clipped", 256, 896, 128, 128, "33602c", ("3f7a34", "4d8c3c", "356b2e", "5b9a46"), 1000, 4); leaves("ivy", 384, 896, 128, 128, "2f5a2c", ("3b6d33", "4f8440", "2e5a2b", "6b9a4c"), 700, 6); leaves("autumn", 512, 896, 128, 128, "7a3c1e", ("d9702a", "e79a34", "b8432a", "c8a03a"), 700, 6)
cell("ripple", 640, 896, 128, 128, "7fb7c4", 120, 30)
for j in range(60): b = rng.uniform(898, 1020); a = rng.uniform(640, 730); rect(a, b, a + rng.uniform(8, 36), b + 1.5, hexc("cfe8ec") * rng.uniform(.8, 1.05), 160, 30)
cell("ashlar", 768, 896, 128, 128, "dcd2bc", 150, 215)
for j in range(4):
    for i in range(3): a, b = 768 + i * 64 - (32 if j % 2 else 0), 896 + j * 32; rect(max(a, 768) + 1, b + 1, min(a + 63, 896), b + 31, hexc("dcd2bc") * rng.uniform(.92, 1.06), 165, 215)
cell("pumpkin", 896, 896, 128, 128, "e2792a", 150, 120)
for j in range(8): rect(896 + j * 16, 896, 896 + j * 16 + 3, 1024, "b9551c", 80, 140); rect(896 + j * 16 + 7, 896, 896 + j * 16 + 11, 1024, "f09440", 175, 110)
col, hgt, rgh, met = (np.asarray(i.resize((A, A), Image.LANCZOS)).astype(np.float32) / 255 for i in (col, hgt, rgh, met))
col = col * (.93 + .12 * fbm(A, 8, 40))[..., None]
save(col, "country_c.jpg", 90); save(half(normal(hgt + .02 * fbm(A, 64, 9, 2), 9, False)), "country_n.jpg", 88); save(half(np.stack([np.ones_like(rgh), np.clip(rgh * (.95 + .1 * fbm(A, 16, 50)), 0, 1), met], -1)), "country_r.jpg", 88)
json.dump(cells, open(OUT + "country.json", "w"))

# fleece and a neutral short coat, for the animals
n = 512; Y, X = np.mgrid[0:n, 0:n].astype(np.float32) / n; r = np.random.default_rng(21); c = r.random((520, 2)); best = np.full((n, n), 9.0, np.float32)
for cx, cy in c:
    dx, dy = np.abs(X - cx), np.abs(Y - cy); best = np.minimum(best, np.hypot(np.minimum(dx, 1 - dx), np.minimum(dy, 1 - dy)))
k = np.clip(1 - best / .040, 0, 1) ** .6; curl = fbm(n, 40, 90, 3); tone = (.82 + .20 * k) * (.90 + .22 * curl) * (.93 + .14 * fbm(n, 4, 91)); save(half(tone[..., None] * np.array([.97, .93, .84])), "fleece_c.jpg"); save(half(normal(k * .8 + curl * .5, 9)), "fleece_n.jpg")
h = nd.gaussian_filter(r.random((n, n)).astype(np.float32), (13, .9), mode="wrap"); h = (h - h.mean()) / h.std(); a = .93 + .05 * h; save(half(np.repeat(np.clip(a * (.92 + .14 * fbm(n, 4, 93)), 0, 1)[..., None], 3, 2)), "coat_c.jpg"); save(half(normal(h * .12, 6)), "coat_n.jpg")
