# SPDX-License-Identifier: Apache-2.0
"""Draws the small prop textures. Usage: textures.py <cc0 src dir> <out dir>"""
import sys, math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd
SRC, OUT = sys.argv[1].rstrip("/") + "/", sys.argv[2].rstrip("/") + "/"; rng = np.random.default_rng(4)
NAVY, CORAL, WHITE, CREAM, SKY, SUN = (27, 45, 88), (240, 104, 82), (250, 248, 242), (244, 232, 208), (96, 178, 214), (247, 193, 72)
def arr(a, n, q=90): Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(OUT + n, quality=q)
def normal(h, s, sx=1.0): dx, dy = np.gradient(h, axis=1) * s * sx, np.gradient(h, axis=0) * s; n = np.stack([-dx, dy, np.ones_like(h)], -1); return n / np.linalg.norm(n, axis=-1, keepdims=True) * .5 + .5
def pinwheel(d, cx, cy, r, cols, a0=0, n=6):
    """The mark: curved sails around a hub."""
    for i in range(n):
        a = a0 + i * 2 * math.pi / n; w = 2 * math.pi / n; p = [(cx, cy)]
        for k in range(13): t = k / 12; p.append((cx + r * t ** .8 * math.cos(a + .75 * t), cy + r * t ** .8 * math.sin(a + .75 * t)))
        for k in range(13): t = k / 12; q = 1 - .42 * t; p.append((cx + r * q * math.cos(a + .75 + w * .92 * t), cy + r * q * math.sin(a + .75 + w * .92 * t)))
        d.polygon(p, fill=cols[i % len(cols)])
    d.ellipse([cx - r * .13, cy - r * .13, cx + r * .13, cy + r * .13], fill=cols[-1] if len(cols) > 2 else cols[0])
def letters(d, x, y, h, c, w=None):
    """F and W drawn as strokes, so no font file is needed."""
    w = w or h * .2; f = [(x, y, x + w, y + h), (x, y, x + h * .62, y + w), (x, y + h * .42, x + h * .5, y + h * .42 + w)]
    for b in f: d.rectangle(b, fill=c)
    x += h * .8; W = h * 1.15; pts = [(x, y), (x + W * .27, y + h), (x + W * .5, y + h * .3), (x + W * .73, y + h), (x + W, y)]
    for (a, b), (e, g) in zip(pts, pts[1:]): d.polygon([(a - w * .5, b), (a + w * .55, b), (e + w * .55, g), (e - w * .5, g)], fill=c)
# club face, 90 by 60 mm: milled metal, grooves over the middle
W, H = 720, 480; col = np.full((H, W), .80) + rng.normal(0, .012, (H, W)); col = nd.gaussian_filter1d(col, 5, axis=1); hh = np.zeros((H, W)); y, x = np.mgrid[0:H, 0:W]
for k in range(13):
    yy = 60 + k * 30; m = (abs(y - yy) < 3) & (x > 190) & (x < 600); hh[m] = -1; col[m] = .33
blast = (x > 180) & (x < 610) & (y > 30) & (y < 450); col[blast & (hh == 0)] *= .90; hh = nd.gaussian_filter(hh, 1) + nd.gaussian_filter1d(rng.normal(0, .05, (H, W)), 4, axis=1); arr(np.repeat(col[..., None], 3, 2) * [1, 1, 1.01], "face_c.jpg"); arr(normal(hh, 2.2), "face_n.jpg")
# wood club face: darker, short score lines at the sides, small mark
im = Image.new("RGB", (512, 256), (96, 102, 112)); d = ImageDraw.Draw(im)
for k in range(8):
    yy = 44 + k * 24
    for a, b in ((60, 190), (322, 452)): d.line([(a + k * 3, yy), (b - 0 * k, yy)], fill=(232, 236, 240), width=4)
pinwheel(d, 256, 128, 26, [CORAL, WHITE]); im.save(OUT + "face_wood.jpg", quality=92)
# grip: fine diagonal pattern
n = 256; y, x = np.mgrid[0:n, 0:n] / n * 2 * np.pi; h = np.maximum(np.sin(x * 8 + y * 8), np.sin(x * 8 - y * 8)); arr(normal(h, 2.2), "grip_n.jpg"); g = .055 + .035 * (h > .3); arr(np.stack([g, g, g * 1.08], -1), "grip_c.jpg")
# ball: 392 dimples in an equal-angle map
W, H = 1024, 512; lat = (0.5 - (np.arange(H) + .5) / H) * np.pi; lon = (np.arange(W) + .5) / W * 2 * np.pi; P = np.stack([np.cos(lat)[:, None] * np.cos(lon)[None], np.cos(lat)[:, None] * np.sin(lon)[None], np.repeat(np.sin(lat)[:, None], W, 1)], -1)
N = 392; i = np.arange(N) + .5; z = 1 - 2 * i / N; a = i * math.pi * (1 + 5 ** .5); C = np.stack([np.sqrt(1 - z * z) * np.cos(a), np.sqrt(1 - z * z) * np.sin(a), z], -1)
best = np.full((H, W), -1.0)
for c in C: best = np.maximum(best, P @ c)
ang = np.arccos(np.clip(best, -1, 1)); r0 = .082; h = -np.clip(1 - (ang / r0) ** 2, 0, 1) ** .8; h = nd.gaussian_filter(h, .8, mode="wrap")
dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2 / np.maximum(np.cos(lat)[:, None], .08); dy = np.gradient(h, axis=0); s = 4.2; nn = np.stack([-dx * s, dy * s, np.ones_like(h)], -1); nn /= np.linalg.norm(nn, axis=-1, keepdims=True); arr(nn * .5 + .5, "ball_n.jpg", 92)
im = Image.new("RGB", (W, H), (249, 249, 246)); d = ImageDraw.Draw(im); pinwheel(d, 512, 236, 34, [CORAL, NAVY]); d.rectangle([452, 284, 572, 290], fill=NAVY); base = np.asarray(im) / 255 * (1 + .10 * h[..., None]); arr(base, "ball_c.jpg", 92)
# bag wrap: 1024 around by 1024 up; the front is at the centre
im = Image.new("RGB", (1024, 1024), NAVY); d = ImageDraw.Draw(im)
d.polygon([(0, 700), (1024, 430), (1024, 520), (0, 790)], fill=WHITE); d.polygon([(0, 802), (1024, 532), (1024, 690), (0, 960)], fill=CORAL); d.rectangle([0, 0, 1024, 60], fill=WHITE); d.rectangle([0, 60, 1024, 74], fill=CORAL); d.rectangle([0, 990, 1024, 1024], fill=(20, 30, 60))
for cx in (512, 0, 1024): pinwheel(d, cx, 230, 92, [WHITE, CORAL])
for x0 in (180, 700): letters(d, x0, 185, 92, WHITE)
fab = np.asarray(Image.open(SRC + "Fabric030_1K-JPG_Color.jpg").convert("L")).astype(float); fab = fab / nd.gaussian_filter(fab, 30); arr(np.asarray(im) / 255 * (1 + (fab[..., None] - 1) * .25), "bag_c.jpg"); Image.open(SRC + "Fabric030_1K-JPG_NormalGL.jpg").convert("RGB").resize((512, 512)).save(OUT + "fabric_n.jpg", quality=85)
im = Image.new("RGB", (256, 256), WHITE); d = ImageDraw.Draw(im); pinwheel(d, 128, 128, 104, [CORAL, NAVY]); im.save(OUT + "mark.jpg", quality=92)
im = Image.new("RGB", (256, 256), NAVY); d = ImageDraw.Draw(im); pinwheel(d, 128, 128, 104, [WHITE, CORAL]); im.save(OUT + "mark_navy.jpg", quality=92)
# flag: u runs from the pole to the tip
im = Image.new("RGB", (512, 360), CORAL); d = ImageDraw.Draw(im); d.rectangle([0, 0, 24, 360], fill=WHITE); d.polygon([(24, 360), (512, 360), (512, 250), (24, 330)], fill=NAVY); d.polygon([(24, 330), (512, 250), (512, 230), (24, 312)], fill=WHITE); pinwheel(d, 262, 150, 96, [WHITE, (255, 214, 130)]); f = np.asarray(Image.open(SRC + "Fabric030_1K-JPG_Color.jpg").convert("L").resize((512, 360))).astype(float); arr(np.asarray(im) / 255 * (1 + (f / f.mean() - 1)[..., None] * .12), "flag_c.jpg")
# wood from a photo, warm and clean
for n, g, t in (("wood", 1.32, (1, 1, 1)), ("teak", 1.05, (1, .97, .95))):
    w = np.asarray(Image.open(SRC + "wood_shutter_diff.jpg").convert("RGB").crop((60, 0, 190, 1024)).rotate(90, expand=True).resize((512, 128))) / 255.0; w = w.mean(-1, keepdims=True); w = (w / w.mean()) ** .7 * np.array([.62, .42, .25]) * g * np.array(t); arr(w, n + "_c.jpg")
# sails, balloon, towel stripes
im = Image.new("RGB", (512, 512), WHITE); d = ImageDraw.Draw(im); 
for k in range(1, 8): d.line([(0, k * 64), (512, k * 64 - 12)], fill=(222, 222, 216), width=2)
d.rectangle([0, 0, 512, 10], fill=(225, 225, 220)); im.save(OUT + "sail_white.jpg", quality=90)
for name, c0, c1 in (("sail_coral", CORAL, WHITE), ("sail_blue", (36, 104, 176), SUN)):
    im = Image.new("RGB", (512, 512), c0); d = ImageDraw.Draw(im)
    d.polygon([(0, 300), (512, 250), (512, 330), (0, 380)], fill=c1)
    for k in range(1, 8): d.line([(0, k * 64), (512, k * 64 - 12)], fill=tuple(int(v * .86) for v in c0), width=2)
    im.save(OUT + name + ".jpg", quality=90)
im = Image.new("RGB", (1024, 512), CORAL); d = ImageDraw.Draw(im)                       # balloon: 16 gores, a sunburst over waves
gc = [CORAL, WHITE, NAVY, WHITE]
for k in range(16):
    x = k * 64; d.rectangle([x, 0, x + 63, 511], fill=gc[k % 4])
    if k % 2: d.polygon([(x, 300), (x + 64, 230), (x + 64, 330), (x, 400)], fill=SUN)
    else: d.polygon([(x, 230), (x + 64, 300), (x + 64, 400), (x, 330)], fill=SUN)
    d.line([(x, 0), (x, 512)], fill=(60, 60, 80), width=2)
im.save(OUT + "balloon.jpg", quality=90)
im = Image.new("RGB", (256, 256), WHITE); d = ImageDraw.Draw(im)
for k in range(8): d.rectangle([k * 32, 0, k * 32 + 15, 256], fill=SKY)
im.save(OUT + "towel.jpg", quality=90)
im = Image.new("RGB", (128, 128), (214, 190, 140)); d = ImageDraw.Draw(im)
for k in range(-4, 9): d.line([(k * 32, 128), (k * 32 + 64, 0)], fill=(158, 130, 84), width=7); d.line([(k * 32 + 9, 128), (k * 32 + 73, 0)], fill=(236, 214, 168), width=5)
im.save(OUT + "rope.jpg", quality=90)
im = Image.new("RGB", (256, 256), (176, 128, 74)); d = ImageDraw.Draw(im)                # wicker
for r in range(16):
    for c in range(16):
        k = (r + c) % 2; x, y = c * 16, r * 16; b = (206, 158, 98) if k else (150, 104, 58); d.rectangle([x + 1, y + 2, x + 15, y + 14] if k else [x + 4, y, x + 12, y + 16], fill=b)
im.save(OUT + "wicker.jpg", quality=90)
im = Image.new("RGB", (256, 512), (18, 24, 40)); d = ImageDraw.Draw(im)                  # phone screen: a small golf clip
for y in range(512): t = y / 512; d.line([(0, y), (256, y)], fill=(int(90 + 80 * t), int(170 + 40 * t), 232) if y < 230 else (int(96 - 30 * (t - .45)), int(178 - 60 * (t - .45)), 74))
d.ellipse([60, 206, 220, 262], fill=(132, 206, 98)); d.line([(150, 120), (150, 236)], fill=WHITE, width=4); d.polygon([(150, 120), (200, 138), (150, 156)], fill=CORAL); d.ellipse([110, 420, 146, 456], fill=(230, 60, 60)); d.ellipse([102, 412, 154, 464], outline=WHITE, width=4); d.rectangle([14, 16, 70, 34], fill=(230, 60, 60)); pinwheel(d, 226, 30, 16, [WHITE]); im.save(OUT + "phone.jpg", quality=90)
