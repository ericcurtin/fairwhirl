# SPDX-License-Identifier: Apache-2.0
"""Texture painting with numpy: bakes positions into UV space, noise, patterns, normal maps."""
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    t = np.asarray(t)
    if t.ndim == np.ndim(a) - 1 or (np.ndim(b) == 1 and t.ndim >= 1 and np.ndim(a) != t.ndim):
        t = t[..., None]
    return np.asarray(a) * (1 - t) + np.asarray(b) * t


def rgb(h):
    """sRGB 0..1 from a hex string."""
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)]) / 255


def bake(uv, at, size):
    """uv (T,3,2) in 0..1 with v up, at (T,3,K). Returns (H,W,K) filled past the island edges, and the mask."""
    H = W = size
    K = at.shape[2]
    out = np.zeros((H, W, K), np.float32)
    hit = np.zeros((H, W), bool)
    p = uv * [W, -H] + [0, H] - .5
    for t in range(len(p)):
        a, b, c = p[t]
        x0, y0 = np.floor(p[t].min(0)).astype(int)
        x1, y1 = np.ceil(p[t].max(0)).astype(int) + 1
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, W), min(y1, H)
        if x1 <= x0 or y1 <= y0:
            continue
        d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if abs(d) < 1e-9:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1), np.arange(y0, y1))
        w1 = ((X - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (Y - a[1])) / d
        w2 = ((b[0] - a[0]) * (Y - a[1]) - (X - a[0]) * (b[1] - a[1])) / d
        w0 = 1 - w1 - w2
        m = (w0 >= -.02) & (w1 >= -.02) & (w2 >= -.02)
        if m.any():
            out[y0:y1, x0:x1][m] = (w0[m, None] * at[t, 0] + w1[m, None] * at[t, 1] + w2[m, None] * at[t, 2])
            hit[y0:y1, x0:x1] |= m
    if not hit.any():
        return out, hit
    i = nd.distance_transform_edt(~hit, return_distances=False, return_indices=True)
    return out[i[0], i[1]], hit


def _hash(i, seed):
    x = np.sin(i[..., 0] * 127.1 + i[..., 1] * 311.7 + i[..., 2] * 74.7 + seed * 53.3) * 43758.5453
    return x - np.floor(x)


def noise(p, seed=0):
    """Smooth value noise, -1..1, on (...,3) points."""
    i = np.floor(p); f = p - i; f = f * f * (3 - 2 * f)
    r = 0
    for c in range(8):
        o = np.array([c & 1, c >> 1 & 1, c >> 2 & 1])
        w = np.prod(np.where(o, f, 1 - f), axis=-1)
        r = r + w * _hash(i + o, seed)
    return r * 2 - 1


def fbm(p, n=4, seed=0):
    r, a, s = 0, .5, 0
    for k in range(n):
        r = r + a * noise(p * 2 ** k, seed + k); s += a; a *= .5
    return r / s


def normal_map(h, uv, pos, size, strength=1.0):
    """Tangent space normal map (glTF, green up) from a height map in metres. Uses the real texel size."""
    e1, e2 = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    au = np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]).sum() * size * size
    a3 = np.linalg.norm(np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0]), axis=1).sum()
    px = np.sqrt(a3 / max(au, 1e-9))
    gy, gx = np.gradient(h)
    n = np.stack([-gx / px * strength, gy / px * strength, np.ones_like(h)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * .5 + .5


def save(a, path, q=90):
    a = np.clip(a * 255 + .5, 0, 255).astype(np.uint8)
    Image.fromarray(a).save(path, **({"quality": q, "subsampling": 0} if path.endswith("jpg") else {}))
    return path


def islands(ft):
    """Island id of each face from its uv indices."""
    p = {}

    def find(a):
        while p.setdefault(a, a) != a:
            p[a] = p[p[a]]
            a = p[a]
        return a
    for f in ft:
        r = find(f[0])
        for i in f[1:]:
            p[find(i)] = r
    ids = {}
    return np.array([ids.setdefault(find(f[0]), len(ids)) for f in ft])


def pack(uv, isl, area, boost=None, pad=.006):
    """uv: list of (n,2) per face. Scales islands to their real area times a boost, then shelf packs them into 0..1."""
    n = isl.max() + 1
    boost = np.ones(n) if boost is None else boost
    U = [np.concatenate([uv[i] for i in np.where(isl == k)[0]]) for k in range(n)]

    def poly(q):
        x, y = q[:, 0], q[:, 1]
        return abs((x * np.roll(y, -1) - y * np.roll(x, -1)).sum()) / 2
    A = np.zeros(n); B = np.zeros(n)
    for i, k in enumerate(isl):
        A[k] += poly(uv[i]); B[k] += area[i]
    sc = np.sqrt(B / np.maximum(A, 1e-12)) * boost
    lo = np.array([u.min(0) for u in U]); hi = np.array([u.max(0) for u in U])
    sz = (hi - lo) * sc[:, None]
    turn = sz[:, 1] < sz[:, 0]
    sz2 = np.where(turn[:, None], sz[:, ::-1], sz)
    order = np.argsort(-sz2[:, 1])

    def place(g):
        pos, sky = {}, [(0.0, 0.0, 1.0)]  # skyline: x, y, width
        for k in order:
            w, h = sz2[k] * g + pad * 2
            if w > 1:
                return None
            best = None
            for i in range(len(sky)):
                x, y, rest = sky[i][0], 0, w
                if x + w > 1 + 1e-9:
                    continue
                j = i
                while rest > 1e-9:
                    y = max(y, sky[j][1]); rest -= sky[j][2]; j += 1
                if best is None or y + h < best[0]:
                    best = (y + h, x, y)
            if best is None or best[0] > 1:
                return None
            _, x, y = best
            pos[k] = (x + pad, y + pad)
            new = [(x, y + h, w)]
            for a, b, c in sky:
                if a + c <= x + 1e-9 or a >= x + w - 1e-9:
                    new.append((a, b, c)); continue
                if a < x: new.append((a, b, x - a))
                if a + c > x + w: new.append((x + w, b, a + c - x - w))
            sky = sorted(new)
        return pos
    a, b = 0, 20 / max(sz2.max(), 1e-9)
    for _ in range(40):
        m = (a + b) / 2
        if place(m): a = m
        else: b = m
    pos = place(a)
    out = []
    for i, k in enumerate(isl):
        q = (uv[i] - lo[k]) * sc[k] * a
        if turn[k]:
            q = np.stack([sz[k, 1] * a - q[:, 1], q[:, 0]], 1)
        out.append(q + pos[k])
    return out
