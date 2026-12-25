# SPDX-License-Identifier: Apache-2.0
"""Sea stacks and cliff sections made from noise, with normal maps baked from the fine surface.
python3 rocks.py ; blender -b -P boulders.py makes the smaller scanned rocks."""
import io, json, os, sys
import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates
from scipy.spatial import cKDTree
from common import *
from glb import Glb

R = f"{OUT}/rocks"


def nrm(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def noise3(p, seed, px=None):
    """Smooth 3D value noise, -1..1; px = period along x."""
    r = np.random.default_rng(seed)
    n = 32
    g = r.uniform(-1, 1, (n, n, n))
    i = np.floor(p).astype(int)
    f = p - i
    f = f * f * f * (f * (f * 6 - 15) + 10)
    o = 0
    for a in range(8):
        d = np.array([a & 1, a >> 1 & 1, a >> 2 & 1])
        w = np.prod(np.where(d, f, 1 - f), axis=-1)
        k = i + d
        x = k[..., 0] % (px or n)
        o = o + w * g[x % n, k[..., 1] % n, k[..., 2] % n]
    return o


def fbm(p, seed, octaves=4, px=None):
    o, a = 0, 1
    for k in range(octaves):
        o = o + a * noise3(p * 2 ** k, seed + k, px * 2 ** k if px else None)
        a *= 0.5
    return o / 1.8


def blocks(p, size, seed, lo, hi, wrap=None):
    """Bedded block pattern: height per block and distance to the joints."""
    r = np.random.default_rng(seed)
    size = np.array(size, float)
    if wrap:
        size[0] = wrap / max(1, round(wrap / size[0]))
    n = np.ceil((np.array(hi) - lo) / size).astype(int) + 2
    c = np.stack(np.meshgrid(*[np.arange(k) for k in n], indexing="ij"), -1).reshape(-1, 3)
    bed = r.uniform(0, 1, (n[1], 2))
    q = c + r.uniform(0.15, 0.85, c.shape) * [1, 0.45, 1]
    q[:, 0] += bed[c[:, 1], 0]
    val = r.uniform(-1, 1, len(c)) * 0.65 + (bed[c[:, 1], 1] - 0.5) * 1.1
    pts = lo + (q - 1) * size
    if wrap:
        pts[:, 0] = lo[0] + (pts[:, 0] - lo[0]) % wrap
        pts = np.concatenate([pts, pts + [wrap, 0, 0], pts - [wrap, 0, 0]])
        val = np.tile(val, 3)
    t = cKDTree(pts / size)
    d, i = t.query(p.reshape(-1, 3) / size, 2, workers=4)
    return val[i[:, 0]].reshape(p.shape[:-1]), (d[:, 1] - d[:, 0]).reshape(p.shape[:-1])


def displace(p, s, seed, lo, hi, wrap=None):
    """Outward offset in metres for a surface point: big bulges, beds with ledges, a few upright joints. s = overall scale."""
    per = lambda L: (round(wrap / L), [round(wrap / L) / wrap, 1 / L, 1 / L]) if wrap else (None, 1 / L)
    f = lambda L, sd, o=1: (lambda q: fbm(p * q[1], seed + sd, o, q[0]))(per(L * s))
    r = np.random.default_rng(seed)
    y = p[..., 1] + 0.55 * s * f(8, 30) + 0.16 * s * f(2.4, 31)
    if not wrap:
        y = y + 0.10 * p[..., 0]
    th = np.concatenate([r.uniform(1.5, 3.2, 1), r.choice([0.35, 0.6, 1.1, 1.9, 2.8], 200, p=[0.22, 0.26, 0.24, 0.18, 0.10]) * r.uniform(0.8, 1.25, 200)]) * s
    top = np.cumsum(th) + lo[1] - 2 * s
    k = np.searchsorted(top, y).clip(1, 200)
    h = th[k]
    e = np.minimum(y - top[k - 1], top[k] - y)
    bed = r.uniform(-1, 1, 202)[k] * np.clip(h / (1.2 * s), 0.35, 1)
    # beds fade in and out along the face, so no line runs right around
    m = np.clip(0.55 + 1.3 * f(5, 32, 2), 0, 1)
    q = p.copy()
    q[..., 1] = np.floor(k / 3) * 7.0 * s + lo[1]
    a, ea = blocks(q, (3.6 * s, 7.0 * s, 3.6 * s), seed, np.array([lo[0], lo[1], lo[2]]), np.array([hi[0], lo[1] + 70 * 7.0 * s / 3 * 0.2 + 7, hi[2]]), wrap)
    mv = np.clip(0.35 + 1.5 * f(4, 33, 2), 0, 1)
    rnd = np.clip(e / (0.16 * s), 0, 1) ** 0.5
    jnt = np.clip(ea * 9, 0, 1) ** 0.5
    fine = f(0.9, 34, 4)
    rid = 1 - np.abs(f(1.7, 35, 3)) * 2
    o = 1.25 * f(9, 36, 2) + 0.55 * f(3.2, 37, 3) + 0.50 * bed * m + 0.30 * a * mv - 0.22 * (1 - rnd) * m - 0.30 * (1 - jnt) * mv + 0.13 * fine + 0.12 * rid
    return s * o, np.clip(1 - 0.55 * (1 - rnd) * m - 0.6 * (1 - jnt) * mv - 0.25 * np.clip(-fine, 0, 1), 0, 1) * 0.5


def sample(tex, u, v):
    n = tex.shape[0]
    c = np.stack([(v % 1) * n, (u % 1) * n])
    return np.stack([map_coordinates(tex[..., k], c, order=1, mode="grid-wrap") for k in range(tex.shape[2])], -1)


def colour(P, N, crack, cav, wet, seed, grass=0.0, tile=14.0):
    """Limestone colour: scan by triplanar, tinted beds, dark joints, wet foot."""
    t = lin(load(f"{OUT}/ground/rock_c.jpg", 2048))
    w = np.abs(N) ** 4
    w /= w.sum(-1, keepdims=True)
    q = P / tile
    c = sample(t, q[..., 2], -q[..., 1]) * w[..., :1] + sample(t, q[..., 0], q[..., 2]) * w[..., 1:2] + sample(t, q[..., 0], -q[..., 1]) * w[..., 2:]
    m = c.mean((0, 1))
    c = m * (c / m) ** 0.8
    bed = noise3(np.stack([P[..., 0] * 0.03, P[..., 1] * 0.75, P[..., 2] * 0.03], -1), seed + 70)[..., None]
    big = fbm(P * 0.16, seed + 71, 3)[..., None]
    c = c * (1 + 0.16 * bed + 0.16 * big)
    c = c * (1 + np.array([0.10, 0.0, -0.16]) * np.clip(big + bed * 0.5, -1, 1))
    c = c * (0.50 + 0.50 * np.clip(crack * 2.0, 0, 1))[..., None] * np.clip(0.62 + 0.5 * cav, 0.35, 1.15)[..., None]
    up = np.clip((N[..., 1] - 0.45) * 2.5, 0, 1)[..., None]
    c = c * 1.22
    c = c + (c * 1.10 + 0.05 - c) * up
    if grass:
        g = np.clip((N[..., 1] - 0.55) * 4 + fbm(P * 0.6, seed + 72, 3) * 1.2 + (P[..., 1] / P[..., 1].max() - 0.8) * 3, 0, 1)[..., None] * grass
        c = c * (1 - g) + np.array([0.16, 0.24, 0.05]) * (0.8 + 0.5 * big) * g
    if wet:
        h = P[..., 1] + 0.35 * fbm(P * 0.7, seed + 73, 3)
        k = np.clip((wet - h) / 0.5, 0, 1)[..., None]
        algae = np.clip((wet * 0.45 - h) / 0.4, 0, 1)[..., None]
        salt = np.exp(-((h - wet - 0.35) / 0.3) ** 2)[..., None] * 0.18
        c = c * (1 - k) + c * np.array([0.34, 0.31, 0.27]) * k
        c = c * (1 - algae) + np.array([0.035, 0.05, 0.02]) * algae
        c = c + salt * (0.8 - c)
        return np.clip(c, 0, 1), np.clip(0.90 - 0.36 * k[..., 0], 0.45, 1)
    return np.clip(c, 0, 1), np.full(c.shape[:2], 0.88)


def jpg(a, q=86):
    b = io.BytesIO()
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(b, "JPEG", quality=q, subsampling=0, optimize=True)
    return b.getvalue()


INFO = {}


def build(name, surf, dims, lods, wrap_u, seed, wet=0, grass=0.0, tw=1024, th=1024, kind="stack"):
    """surf(u, v) gives points for arrays in 0..1; v = 0 at the foot."""
    u, v = np.meshgrid((np.arange(tw) + 0.5) / tw, 1 - (np.arange(th) + 0.5) / th)
    P, crack = surf(u, v)
    du = (np.roll(P, -1, 1) - np.roll(P, 1, 1))
    if not wrap_u:
        du = np.gradient(P, axis=1)
    elif wrap_u is not True:  # flat section that repeats sideways
        du[:, 0] += [wrap_u, 0, 0]; du[:, -1] += [wrap_u, 0, 0]
    dv = -np.gradient(P, axis=0)
    N = nrm(np.cross(du, dv))
    from scipy.ndimage import gaussian_filter
    m = ("nearest", "wrap" if wrap_u else "nearest", "nearest")
    lap = lambda s: ((P - np.stack([gaussian_filter(P[..., k] - (0 if wrap_u in (0, True) or k else u * wrap_u), s, mode=m[:2]) + (0 if wrap_u in (0, True) or k else u * wrap_u) for k in range(3)], -1)) * N).sum(-1)
    cav = np.clip(lap(6) / dims * 60, -1, 1) * 0.5 + np.clip(lap(24) / dims * 22, -1, 1) * 0.6
    col, rough = colour(P, N, crack, cav, wet, seed, grass)
    ao = np.clip(0.78 + 0.45 * cav, 0.25, 1)
    g = Glb()
    prim = []
    for i, (nu, nv) in enumerate(lods):
        U, V = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1))
        # fit the coarse mesh to a smoothed surface so its edges do not jump between blocks
        k = max(1.0, tw / nu * 0.17)
        off = u * wrap_u if wrap_u not in (0, True) else 0
        Ps = np.stack([gaussian_filter(P[..., a] - (off if a == 0 else 0), (k * th / tw * nu / nv * 0.7, k), mode=m[:2]) + (off if a == 0 else 0) for a in range(3)], -1)
        ii = np.clip(((1 - V) * th - 0.5), 0, th - 1)
        jj = U * tw - 0.5
        base = lambda A: np.stack([map_coordinates(A[..., a] - (off if a == 0 else 0), [ii, jj], order=1, mode="grid-wrap" if wrap_u else "nearest") for a in range(3)], -1)
        Q = base(Ps)
        if wrap_u not in (0, True):
            Q[..., 0] += U * wrap_u
        for e in (0, -1):  # foot and rim keep their exact line
            Q[e] = base(P)[e]
            if wrap_u not in (0, True):
                Q[e, :, 0] += U[e] * wrap_u
        dU = np.gradient(Q, axis=1)
        if wrap_u:
            dU[:, 0] = dU[:, -1] = Q[:, 1] - Q[:, 0] + Q[:, -1] - Q[:, -2]
        NN = nrm(np.cross(dU, np.gradient(Q, axis=0)))
        if name.startswith("stack"):
            NN[-1] = nrm(NN[-2].mean(0) + [0, 1, 0]); Q[-1] = Q[-1].mean(0)
        if i == 0:
            # tangent space normal map against the interpolated coarse mesh
            y, x = (1 - (np.arange(th) + 0.5) / th) * nv, (np.arange(tw) + 0.5) / tw * nu
            X, Y = np.meshgrid(x, y)
            it = lambda A: np.stack([map_coordinates(A[..., a], [Y, X], order=1, mode="nearest") for a in range(3)], -1)
            nl, tl = nrm(it(NN)), it(dU)
            tl = nrm(tl - nl * (tl * nl).sum(-1, keepdims=True))
            bl = np.cross(nl, tl)
            nm = nrm(np.stack([(N * tl).sum(-1), (N * bl).sum(-1), np.maximum((N * nl).sum(-1), 0.15)], -1))
        a, b = np.meshgrid(np.arange(nv), np.arange(nu), indexing="ij")
        q = (a * (nu + 1) + b).ravel()
        f = np.concatenate([np.column_stack([q, q + 1, q + nu + 2]), np.column_stack([q, q + nu + 2, q + nu + 1])])
        prim.append(dict(v=Q.reshape(-1, 3), n=NN.reshape(-1, 3), uv=np.stack([U, 1 - V], -1).reshape(-1, 2), f=f))
    mat = g.material("rock", g.texture(data=jpg(srgb(col))), g.texture(data=jpg(nm * 0.5 + 0.5, 88)),
                     g.texture(data=jpg(np.dstack([ao, rough, np.zeros_like(ao)]), 80)), rough=1.0)
    g.j["materials"][mat]["occlusionTexture"] = dict(index=2)
    for i, p in enumerate(prim):
        g.mesh(f"lod{i}", [(mat, p)])
    os.makedirs(R, exist_ok=True)
    g.save(f"{R}/{name}.glb")
    sz = np.ptp(prim[0]["v"], axis=0)
    INFO[name] = dict(file=f"rocks/{name}.glb", kind=kind, size=[round(float(x), 2) for x in sz], triangles=[len(p["f"]) for p in prim])
    if kind == "wall":
        INFO[name]["repeat_x"] = wrap_u
    print(name, INFO[name], os.path.getsize(f"{R}/{name}.glb") // 1024, "KB", flush=True)


def stack(name, H, rx, rz, seed, s, lean=0.06, waist=0.10, grass=0.7, wet=1.6):
    lo, hi = np.array([-rx * 1.6, -3, -rz * 1.6]), np.array([rx * 1.6, H + 3, rz * 1.6])

    def surf(u, v):
        a = u * 2 * np.pi
        # last quarter of v runs over the top
        t = np.clip(v / 0.80, 0, 1)
        k = np.clip((v - 0.80) / 0.20, 0, 1)
        y = -1.0 + t * (H + 1.0)
        prof = 1 - waist * np.sin(np.pi * np.clip(t * 1.5, 0, 1)) - 0.30 * t ** 3 + 0.10 * np.exp(-t * 9)
        r = prof * np.where(k > 0, np.cos(k * np.pi / 2) ** 0.8, 1)
        d = np.stack([np.cos(a), np.zeros_like(a), -np.sin(a)], -1)
        lob = 1 + 0.16 * fbm(np.stack([np.cos(a) * 1.1 + 5, t * 1.3, np.sin(a) * 1.1 + 5], -1), seed + 20, 3)
        P = d * (r * lob)[..., None] * [rx, 0, rz]
        P[..., 1] = y + np.sin(k * np.pi / 2) * rx * 0.16
        P[..., 0] += lean * y
        o, crack = displace(P, s, seed, lo, hi)
        n = nrm(d * np.cos(k * np.pi / 2)[..., None] + np.array([0, 1.0, 0]) * np.sin(k * np.pi / 2)[..., None])
        fade = np.where(k > 0, 1 - 0.75 * k, 1)
        return P + n * (o * fade)[..., None], crack
    build(name, surf, H, [(56, 34), (20, 13)], True, seed, wet, grass, kind="stack")


def wall(name, W, H, seed, s, wet=0, grass=1.0):
    """Cliff section facing +Z, repeating every W metres along X; its top bends back into the land."""
    lo, hi = np.array([0, -4, -8]), np.array([W, H + 4, 8])

    def surf(u, v):
        t = np.clip(v / 0.86, 0, 1)
        k = np.clip((v - 0.86) / 0.14, 0, 1)
        x = u * W
        a = 2 * np.pi * u
        big = 1.5 * np.sin(a + seed) + 0.9 * np.sin(2 * a + seed * 2.1) + 0.5 * np.sin(3 * a + 1)
        z = big * (0.75 + 0.25 * t) + (1 - t) ** 2 * H * 0.10 - t * H * 0.10
        y = -1.5 + t * (H + 1.5)
        P = np.stack([x, y + np.sin(k * np.pi / 2) * 0.6, z - k * 4.0], -1)
        o, crack = displace(P, s, seed, lo, hi, W)
        n = nrm(np.stack([np.zeros_like(k), np.sin(k * np.pi / 2), np.cos(k * np.pi / 2) + 0.01], -1))
        P = P + n * (o * (1 - 0.7 * k))[..., None]
        P[..., 0] -= W / 2
        return P, crack
    build(name, surf, H, [(60, 30), (20, 11)], W, seed, wet, grass, kind="wall")


def lump(name, L, H, D, seed, s, wet=0, grass=0.0, parts=1, kind="outcrop"):
    """Free-standing rock on a L x D foot: one bedded mass, or several leaning blocks merged into one skin."""
    r = np.random.default_rng(seed)
    lo, hi = np.array([-L, -4, -D]), np.array([L, H + 4, D])
    a0 = np.sort(r.uniform(0, 2 * np.pi, parts * 3))
    top = r.uniform(0.35, 1.0, parts * 3)

    def surf(u, v):
        a = u * 2 * np.pi
        # squarish plan, heights changing around it so the top edge is broken
        t = np.clip(v / 0.72, 0, 1)
        k = np.clip((v - 0.72) / 0.28, 0, 1)
        ca, sa = np.cos(a), np.sin(a)
        sq = (np.abs(ca) ** 3 + np.abs(sa) ** 3) ** (-1 / 3)
        w = np.exp(3.5 * (np.cos(a[..., None] - a0) - 1) * 2)
        rim = H * (0.62 + 0.38 * (w * top).sum(-1) / w.sum(-1))
        lob = 1 + 0.22 * fbm(np.stack([ca * 1.2 + 5, t * 0.8 + seed, sa * 1.2 + 5], -1), seed + 20, 3)
        q = sq * lob * (1 - 0.26 * t ** 2 + 0.12 * (1 - t) ** 3) * np.where(k > 0, 1 - k ** 1.4, 1)
        P = np.stack([ca * q * L / 2, -0.8 + t * (rim + 0.8), -sa * q * D / 2], -1)
        P[..., 1] += (H * 0.86 - rim) * k ** 1.2 + 0.05 * H * np.sin(k * np.pi)
        P[..., 0] += 0.10 * P[..., 1] * np.sin(seed)
        o, crack = displace(P, s, seed, lo, hi)
        n = nrm(np.stack([ca / L, np.zeros_like(a), -sa / D], -1))
        n = nrm(n * np.cos(k * 1.35)[..., None] + np.array([0, 1.0, 0]) * np.sin(k * 1.35)[..., None])
        P = P + n * (o * np.clip(1 - 0.8 * k, 0, 1))[..., None]
        P[..., 1] += 0.35 * s * fbm(P * 0.9 / s, seed + 61, 3) * np.clip(k * 3, 0, 1) * (1 - k ** 4)
        return P, crack
    build(name, surf, max(H, L * 0.7), [(48, 26), (18, 9)], True, seed, wet, grass, kind=kind)


if __name__ == "__main__":
    j = f"{R}/rocks.json"
    if os.path.exists(j):
        INFO = json.load(open(j))["rocks"]
    todo = dict(
        stack_a=lambda n: stack(n, 26.0, 8.5, 7.0, 11, 1.5, 0.05, 0.16),
        stack_b=lambda n: stack(n, 20.0, 6.5, 5.6, 23, 1.25, -0.08, 0.10),
        stack_c=lambda n: stack(n, 8.0, 4.2, 3.4, 37, 0.8, 0.05, 0.05, 0.3, 1.2),
        cliff_a=lambda n: wall(n, 24.0, 16.0, 41, 1.3, 1.6),
        cliff_b=lambda n: wall(n, 24.0, 10.0, 53, 1.0, 0),
        outcrop_a=lambda n: lump(n, 12.0, 8.0, 8.0, 61, 1.1, 0, 0.8, 2),
        outcrop_b=lambda n: lump(n, 9.0, 11.0, 6.5, 67, 1.2, 0, 0.6, 1),
        outcrop_c=lambda n: lump(n, 8.0, 5.0, 5.5, 73, 0.9, 1.0, 0.0, 2))
    want = sys.argv[1:] or list(todo)
    for n in want:
        todo[n](n)
        json.dump(dict(rocks=INFO), open(j, "w"), indent=1)
