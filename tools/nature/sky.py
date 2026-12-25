# SPDX-License-Identifier: Apache-2.0
"""Sky panoramas: upper hemisphere JPEGs, small RGBE light maps and sky.json."""
import json, os, sys
import numpy as np
from PIL import Image
from common import SRC, OUT, save, srgb, lin, lum

# mid: exposure, target median sky luminance; sat: colour push; warm: channel gain; azure: turn violet blues to azure;
# haze: colour laid over the last few degrees above the horizon, warm fades out towards the zenith
SKIES = {
    "day": dict(src="kloofendal_48d_partly_cloudy_puresky", mid=0.31, sat=1.25, warm=(1.0, 1.0, 1.0), azure=0.72, haze=(0.62, 0.80, 0.98), sun=(1.0, 0.95, 0.86), ratio=5.0),
    "gold": dict(src="kloppenheim_06_puresky", mid=0.32, sat=1.45, warm=(1.25, 1.0, 0.72), azure=0.25, haze=(1.0, 0.66, 0.34), sun=(1.0, 0.72, 0.42), ratio=3.2),
    "bright": dict(src="rustig_koppie_puresky", mid=0.24, sat=1.12, warm=(1.0, 1.0, 1.0), azure=0.72, haze=(0.66, 0.84, 1.0), sun=(1.0, 0.96, 0.90), ratio=5.5),
}


def read_hdr(p):
    b = open(p, "rb").read()
    i = b.index(b"\n\n") + 2
    j = b.index(b"\n", i)
    t = b[i:j].split()
    h, w = int(t[1]), int(t[3])
    d = np.frombuffer(b, np.uint8, offset=j + 1)
    if not (d[0] == 2 and d[1] == 2):
        px = d[: h * w * 4].reshape(h, w, 4)
    else:
        px = np.empty((h, 4, w), np.uint8)
        q = j + 1
        for y in range(h):
            q += 4
            for c in range(4):
                x, row = 0, px[y, c]
                while x < w:
                    n = b[q]
                    if n > 128:
                        n -= 128
                        row[x:x + n] = b[q + 1]
                        q += 2
                    else:
                        row[x:x + n] = np.frombuffer(b, np.uint8, n, q + 1)
                        q += 1 + n
                    x += n
        px = px.transpose(0, 2, 1)
    return px[..., :3].astype(np.float32) * np.exp2(px[..., 3:].astype(np.float32) - 136)


def upper(i):
    """Upper half of the panorama; decoding is slow, so keep a cache."""
    p = f"{SRC}/hdri/{i}.npy"
    if not os.path.exists(p):
        a = read_hdr(f"{SRC}/hdri/{i}.hdr")
        np.save(p, np.minimum(a[: len(a) // 2], 6e4).astype(np.float16))
    return np.load(p).astype(np.float32)


def rgbe(a):
    m = np.maximum(a.max(2), 1e-9)
    e = np.ceil(np.log2(m))
    return np.dstack([np.clip(a / np.exp2(e)[..., None] * 256, 0, 255), np.clip(e + 128, 0, 255)]).astype(np.uint8)


def box(a, h, w):
    H, W = a.shape[:2]
    return a.reshape(h, H // h, w, W // w, 3).mean((1, 3))


def shoulder(x, a=0.45):
    """Linear up to a, then a soft roll-off to 1."""
    return np.where(x < a, x, a + (1 - a) * (1 - np.exp(-(x - a) / (1 - a))))


def grade(a, s):
    e = np.linspace(1, 0, a.shape[0], dtype=np.float32)[:, None, None]
    a = a * (1 + (np.array(s["warm"], np.float32) - 1) * (1 - e) ** 1.5)
    l = lum(a)[..., None]
    a = np.maximum(l + (a - l) * s["sat"], 0)
    b = np.clip((a[..., 2] - a[..., 0]) / np.maximum(a[..., 2], 1e-6), 0, 1) * s["azure"]
    a[..., 0] *= 1 - 0.55 * b
    a[..., 1] *= 1 + 0.12 * b
    a[..., 2] *= 1 + 0.10 * b
    k = np.exp(-(e * 90 / 4.5) ** 1.3) * 0.55
    return a * (1 - k) + np.array(s["haze"], np.float32) * k


def main():
    info = {}
    for name, s in SKIES.items():
        up = upper(s["src"])
        H, W = up.shape[0] * 2, up.shape[1]
        L = lum(up)
        small = L.reshape(H // 16, 8, W // 8, 8).mean((1, 3))
        k = np.unravel_index(small.argmax(), small.shape)
        el = 90 - (k[0] + 0.5) * 8 / H * 180
        az = (k[1] + 0.5) * 8 / W * 360
        a = grade(up * (s["mid"] / np.median(L[H // 8:])), s)
        t = shoulder(a)
        t = np.clip(t, 0, 1)
        save(f"{OUT}/sky/{name}.jpg", srgb(t), 90)
        save(f"{OUT}/sky/{name}_low.jpg", srgb(t.reshape(H // 4, 2, W // 2, 2, 3).mean((1, 3))), 88)
        # light map: sun removed (the game's sun light carries it), soft grassy ground half
        e = box(np.minimum(a, 3.0), 64, 256)
        w = np.cos(np.linspace(np.pi / 2, 0, 64))[:, None, None]
        amb = (e * w).sum((0, 1)) / (w.sum() * 256)
        ground = np.array([0.20, 0.27, 0.12]) * (lum(amb) * 1.0 + 0.9)
        v = np.linspace(0, 1, 64)[:, None, None]
        g = e[-1:].mean(1, keepdims=True) * (1 - v) ** 12 * 0.6 + ground * (1 - (1 - v) ** 12 * 0.6)
        env = np.concatenate([e, np.broadcast_to(g, e.shape)]).astype(np.float32)
        Image.fromarray(rgbe(env), "RGBA").save(f"{OUT}/sky/{name}_env.rgbe.png")
        r3 = lambda c: [round(float(x), 4) for x in c]
        info[name] = dict(sun_azimuth_deg=round(float(az), 2), sun_elevation_deg=round(float(el), 2),
                          horizon=r3(t[-12:].mean((0, 1))), haze=r3(t[-160:-40].mean((0, 1))), zenith=r3(t[:200].mean((0, 1))),
                          ambient=r3(amb), sun_color=list(s["sun"]), sun_to_sky_ratio=s["ratio"])
        print(name, info[name])
    json.dump(info, open(f"{OUT}/sky/sky.json", "w"), indent=1)


if __name__ == "__main__":
    main()
