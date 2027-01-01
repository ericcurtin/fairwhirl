# SPDX-License-Identifier: Apache-2.0
"""Skin, eyes, lashes, brows and mouth."""
import numpy as np
import scipy.sparse as sp
from PIL import Image
from scipy.spatial import cKDTree
import mh, geo
from paint import *

MORPHS = {
    "blink_l": {"eyeBlinkLeft": 1.0},
    "blink_r": {"eyeBlinkRight": 1.0},
    "smile": {"mouthSmileLeft": .62, "mouthSmileRight": .62, "cheekSquintLeft": .5, "cheekSquintRight": .5, "browInnerUp": .15,
              "jawOpen": .10, "mouthUpperUpLeft": .75, "mouthUpperUpRight": .75, "mouthLowerDownLeft": .25, "mouthLowerDownRight": .25},
    "laugh": {"jawOpen": .55, "mouthSmileLeft": .7, "mouthSmileRight": .7, "cheekSquintLeft": .7, "cheekSquintRight": .7,
              "mouthUpperUpLeft": .75, "mouthUpperUpRight": .75, "browInnerUp": .25, "eyeSquintLeft": .5, "eyeSquintRight": .5},
    "frown": {"mouthFrownLeft": .9, "mouthFrownRight": .9, "browDownLeft": .35, "browDownRight": .35, "mouthShrugLower": .5},
    "angry": {"browDownLeft": 1.35, "browDownRight": 1.35, "noseSneerLeft": .8, "noseSneerRight": .8, "eyeSquintLeft": .4,
              "eyeSquintRight": .4, "mouthPressLeft": .5, "mouthPressRight": .5, "mouthFrownLeft": .4, "mouthFrownRight": .4},
    "surprise": {"browInnerUp": 1.4, "browOuterUpLeft": 1.4, "browOuterUpRight": 1.4, "eyeWideLeft": .9, "eyeWideRight": .9,
                 "jawOpen": .45, "mouthFunnel": .45},
    "sad": {"browInnerUp": 1.8, "mouthFrownLeft": .8, "mouthFrownRight": .8, "mouthShrugLower": .4, "eyeSquintLeft": .3,
            "eyeSquintRight": .3, "browDownLeft": .15, "browDownRight": .15},
    "jaw_open": {"jawOpen": .8},
    "smirk": {"mouthSmileLeft": .7, "mouthDimpleLeft": .3, "cheekSquintLeft": .4, "browOuterUpLeft": .6, "mouthPressRight": .3},
    "brows_up": {"browInnerUp": 1.3, "browOuterUpLeft": 1.4, "browOuterUpRight": 1.4},
}

CALM = ("frown", "angry", "sad", "surprise", "jaw_open")


def thin(p, ratio, keep=None, sym=False, facing=0.0):
    """A lighter copy of a part. Weights and morphs come from the nearest old vertices. facing: metres that opposite
    normals count for, so the upper lip never takes points of the lower one."""
    import bl
    v, F, uv = bl.decimate(p.v, p.F, p.uv, ratio, keep, sym)
    a, b = (np.c_[p.v, geo.vnormals(p.v, p.F) * facing], np.c_[v, geo.vnormals(v, F) * facing]) if facing else (p.v, v)
    d, i = cKDTree(a).query(b, 3); w = 1 / (d + 1e-5) ** 2; w /= w.sum(1, keepdims=True)
    f = lambda a: (a[i] * w[..., None]).sum(1)
    return Part(p.name, v, F, uv, f(p.W), {m: f(x) for m, x in p.morphs.items()}, p.mat)


def finer(p):
    """The same part with every face split in four and rounded."""
    n = len(p.v); s = geo.Sheet(p.F, sp.identity(n, format="csr"), p.v).subdiv(); U = []
    for u in p.uv:
        m = (u + np.roll(u, -1, 0)) / 2; c = u.mean(0); U += [np.array([u[i], m[i], c, m[i - 1]]) for i in range(len(u))]
    return Part(p.name, s.v, s.F, U, s.M @ p.W, {k: s.M @ d for k, d in p.morphs.items()}, p.mat)


class Part:
    """One mesh of the character: geometry, corner uvs, bone weights, morphs and its material."""

    def __init__(s, name, v, F, uv, W, morphs=None, mat=None):
        s.name, s.v, s.F, s.uv, s.W, s.morphs, s.mat = name, np.asarray(v, float), F, uv, W, morphs or {}, mat or {}


def rim(h, sd, n=64):
    """The edge of the eye opening, found by looking out from the middle of the eyeball. Angle 0 is +X, 90 is up."""
    c, R = h.ball[sd]
    b = h.bvh()
    out = []
    for a in np.arange(n) * 2 * np.pi / n:
        lo, hi = 0.0, 1.5
        for _ in range(18):
            m = (lo + hi) / 2
            d = np.array([np.cos(a) * np.sin(m), np.sin(a) * np.sin(m), np.cos(m)])
            hit = b.ray_cast(c.tolist(), d.tolist(), R * 1.6)
            if hit[0] is None: lo = m
            else: hi = m
        d = np.array([np.cos(a) * np.sin(hi), np.sin(a) * np.sin(hi), np.cos(hi)])
        out.append(c + d * R * 1.02)
    return np.array(out)


def surface(h, p, off=0.0):
    """Nearest skin point and normal, lifted by off."""
    b = h.bvh(); o, N = [], []
    for q in p:
        a, n, _, _ = b.find_nearest(q.tolist())
        n = np.array(n)
        if n @ (q - h.J["head-2"] + [0, .05, 0]) < 0: n = -n
        o.append(np.array(a) + n * off); N.append(n)
    return np.array(o), np.array(N)


def onto_face(h, x, y, off=0.0):
    """Drops points given in front view on the face."""
    b = h.bvh(); o = []
    for a, c in zip(x, y):
        r = b.ray_cast((a, c, 1.0), (0, 0, -1))
        o.append(np.array(r[0]) + np.array(r[1]) * off if r[0] else (a, c, .1))
    return np.array(o)


def skin(h, hidden, D, size=2048, ao=None):
    """hidden: mask of base vertices covered by clothes. D: the look."""
    b = mh.base()
    sel = [i for i, g in enumerate(b["g"]) if g == "body" and not all(hidden[k] for k in b["f"][i])]
    F = [b["f"][i] for i in sel]; FT = [b["ft"][i] for i in sel]
    isl = islands(FT)
    vt = b["vt"].copy()
    c = np.array([.874, .4834]); d = vt - c; r2 = (d ** 2).sum(1, keepdims=True) / .07 ** 2
    face = d * (1 + 1.5 / (1 + r2)) + c
    cen = h.v[b["f"][sel[0]]].mean(0)
    n = isl.max() + 1
    area = np.array([np.linalg.norm(np.cross(h.v[f[1]] - h.v[f[0]], h.v[f[-1]] - h.v[f[0]])) for f in F])
    boost = np.ones(n) * D.get("limb", .55)
    main = np.zeros(n, bool)
    head = max(range(n), key=lambda k: area[isl == k].sum() * (np.mean([h.v[f[0], 1] for f, i in zip(F, isl) if i == k]) > h.J["neck"][1]))
    for k in range(n):
        q = np.where(isl == k)[0]
        y = np.mean([b["vt"][FT[i]].mean(0) for i in q], 0)
        inner = (y[0] < .16 and .54 < y[1] < .65) or (.25 < y[0] < .45 and .16 < y[1] < .37) or (y[0] > .75 and y[1] < .15)
        main[k] = not inner
        if inner: boost[k] = .3
    boost[head] = 1.0
    uv = [face[t] if i == head else vt[t] for t, i in zip(FT, isl)]
    uv = pack(uv, isl, area, boost)
    ids = np.unique(np.concatenate(F)); mp = -np.ones(len(h.v), int); mp[ids] = np.arange(len(ids))
    T, U, O, I = [], [], [], []
    for f, u, t, k in zip(F, uv, FT, isl):
        for a in range(1, len(f) - 1):
            T.append((f[0], f[a], f[a + 1])); U.append(u[[0, a, a + 1]]); O.append(b["vt"][[t[0], t[a], t[a + 1]]]); I.append(main[k])
    T, U, O = np.array(T), np.array(U), np.array(O)
    N = geo.vnormals(h.v, h.bodyF if hasattr(h, "bodyF") else F)
    A = np.ones(len(h.v)) if ao is None else ao
    at = np.concatenate([h.v[T], N[T], O, np.repeat(np.array(I, float)[:, None, None], 3, 1), A[T][..., None]], 2)
    B, hit = bake(U, at, size)
    col, rough = paint_skin(h, D, B[..., :3].astype(float), B[..., 3:6].astype(float), B[..., 6:8].astype(float), B[..., 8] > .5, B[..., 9].astype(float))
    morphs = {}
    for m, u in MORPHS.items():
        u = {**D.get("moods", {}).get(m, u), **h.spec.get("morphs", {}).get(m, {})}
        for k, w in h.spec.get("mood", {}).items():  # the resting face counts towards the full expression
            if k in u and w > 0 and u[k] > 0: u[k] = min(u[k], max(1.05 - w, .2))
        if m in CALM:  # these replace the resting smile instead of adding to it
            for k, w in h.spec.get("mood", {}).items():
                if k.startswith("mouthSmile"): u[k] = u.get(k, 0) - w
        morphs[m] = h.morph(u)
        if m in D.get("shape", {}):    # brushes on top of the mix, in face units
            import head_a
            morphs[m] = head_a.sculpt(D["shape"][m])(h.v + morphs[m]) - h.v
        if D.get("soft"): morphs[m] = soften(h, morphs[m], D["soft"])
        if D.get("mouth_in"): morphs[m] = follow_lips(h, morphs[m], *D["mouth_in"])
    h.md = morphs
    part = Part("skin", h.v[ids], [[mp[i] for i in f] for f in F], uv, h.W[ids], {m: x[ids] for m, x in morphs.items()},
                dict(color=col, rough=D.get("rough", .5)))
    return finer(part) if D.get("fine") else part


def soften(h, d, it):
    """Evens out how the cheeks move, so a smile lifts them without a crease. Lips, lids and nose stay sharp."""
    e = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; q = (h.v[:13380] - e) / s; x, y = np.abs(q[:, 0]), q[:, 1]
    m = smooth(.30, .52, x) * smooth(-.22, -.42, y) * smooth(-2.1, -1.8, y) * smooth(-1.2, -.8, q[:, 2])
    m *= smooth(1.0, 1.30, np.hypot(x / .50, (y + 1.10) / .17))    # the lips
    m = np.maximum(m, smooth(-1.30, -1.45, y) * smooth(-2.1, -1.8, y) * smooth(-1.2, -.8, q[:, 2]))
    F = h.bodyF; a = d[:13380].copy(); L = geo.lap(F, 13380); k = (.7 * m)[:, None]
    for _ in range(it): a += k * (L @ a - a)
    d = d.copy(); d[:13380] = a
    return d


def follow_lips(h, d, back, it):
    """The inside of the mouth goes along with the lips smoothly, so no point of it sticks out over the teeth."""
    if not hasattr(h, "mouth_bag"):
        e = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; v = h.v[:13380]; q = (v - e) / s; b = h.bvh(); used = np.zeros(13380, bool); used[np.unique(np.concatenate(h.bodyF))] = True
        near = np.where(used & (np.abs(q[:, 0]) < .7) & (q[:, 1] < -.6) & (q[:, 1] > -1.8) & (q[:, 2] > -1.4))[0]
        h.mouth_bag = np.array([i for i in near if b.ray_cast((v[i] + [0, 0, 5e-4]).tolist(), (0, 0, 1))[0] is not None], int); h.mouth_lap = geo.lap(h.bodyF, 13380)[h.mouth_bag]; h.mouth_k = smooth(.12, .22, np.abs(q[h.mouth_bag, 0]))[:, None]
    I = h.mouth_bag; a = d[:13380].copy()
    for _ in range(it): a[I] += h.mouth_k * (h.mouth_lap @ a - a[I])
    a[I, 2] -= back * np.clip(np.linalg.norm(a[I], axis=1) / .006, 0, 1); d = d.copy(); d[:13380] = a
    return d


def tex_at(path, uv):
    t = np.asarray(Image.open(path).convert("RGB"), np.float32) / 255
    H, W = t.shape[:2]
    x = np.clip(uv[..., 0] * W, 0, W - 1).astype(int); y = np.clip((1 - uv[..., 1]) * H, 0, H - 1).astype(int)
    return t[y, x]


def paint_skin(h, D, P, N, O, main, ao):
    base = rgb(D["tone"]); warm = rgb(D["warm"])
    src = tex_at(mh.PACK + "skins/" + D["src"], O)
    col = np.broadcast_to(base, P.shape).copy()
    J = h.J
    s = (h.J["l-eye"][0] - h.J["r-eye"][0])  # distance between the eyes, the unit for the face
    mid = (J["l-eye"] + J["r-eye"]) / 2
    q = (P - mid) / s
    X, Y, Z = np.abs(q[..., 0]), q[..., 1], q[..., 2]
    front = smooth(-.4, .1, Z)
    blob = lambda x, y, rx, ry: np.exp(-((X - x) / rx) ** 2 - ((Y - y) / ry) ** 2) * front
    # soft large colour zones: warmer cheeks, nose, ears, lighter forehead and chin
    col = mix(col, rgb(D.get("light", D["tone"])), .5 * blob(0, .75, .8, .35) + .4 * blob(.45, -.35, .3, .18) + .35 * blob(0, -.25, .12, .4))
    col = mix(col, rgb(D["blush"]), D.get("blush_k", .45) * blob(.68, -.52, .33, .25))
    col = mix(col, rgb(D["blush"]), D.get("nose_k", .25) * blob(0, -.52, .2, .13))
    col = mix(col, warm, .35 * blob(.5, -.02, .42, .2) + .3 * smooth(.95, 1.25, X) * smooth(-.9, -.2, Y) * smooth(.6, .1, Y) + .25 * blob(0, -1.3, .25, .08))
    # hands: warmer knuckles, tips and palms
    for sd in "lr":
        for f in range(1, 6):
            for k, w in ((1, .25), (2, .3), (4, .4)):
                c = J[f"{sd}-finger-{f}-{k}"]
                col = mix(col, rgb(D["blush"]), w * np.exp(-((P - c) ** 2).sum(-1) / .011 ** 2))
    # keep a little real skin variation
    g = src @ np.array([.3, .6, .1])
    lo = nd.gaussian_filter(g, 40); hi = np.clip(g / np.maximum(lo, .05), .86, 1.2)
    k = D.get("detail", .3)
    dens = 1 + (hi - 1) * k
    col *= np.where(main, dens, 1)[..., None]
    if D.get("freckles"):
        n = noise(P * 420, 7); z = smooth(.62, .8, n) * (blob(.45, -.4, .5, .25) + blob(0, -.35, .3, .2))
        col = mix(col, col * [.78, .62, .5], np.clip(z * D["freckles"], 0, .8))
    # lips from the makeup mask
    a, b2 = (tex_at(mh.PACK + "skins/" + n, O) for n in (
        "toigo_light_skin_female_bronze_with_makeup/young_lightskinned_female_diffuse6.png", "toigo_light_skin_female_bronze/young_lightskinned_female_diffuse_Bronze.png"))
    px, py = O[..., 0] * 2048, (1 - O[..., 1]) * 2048
    lip = smooth(.36, .5, np.abs(a - b2).sum(-1)) * (np.abs(px - 1863) < 55) * (np.abs(py - 1058) < 62)
    lip = nd.gaussian_filter(lip.astype(np.float32), D.get("lip_soft", 1.5))
    h.lip = lip
    lc = mix(np.broadcast_to(rgb(D["lip"]), P.shape), rgb(D["lip"]) * .72, .8 * np.exp(-((px - 1863 - D.get("lipline", 0)) / 7) ** 2))
    lc = mix(lc, np.clip(rgb(D["lip"]) * 1.25 + .05 + D.get("lip_sheen", 0), 0, 1), .5 * np.exp(-((px - 1882) / 8) ** 2) * smooth(45, 5, np.abs(py - 1058)))
    col = mix(col, lc, lip * D.get("lip_k", .85))
    # eyes: liner, lid colour and a soft crease
    for sd in "lr":
        r = rim(h, sd, 96)
        h.rims = getattr(h, "rims", {}); h.rims[sd] = r
        c, R = h.ball[sd]
        near = np.linalg.norm(P - c, axis=-1) < R * 2.6
        pp = P[near]
        d, i = cKDTree(r).query(pp)
        up = smooth(-.15, .25, np.sin(i / 96 * 2 * np.pi))
        cc = col[near]
        cc = mix(cc, rgb(D.get("shadow", D["warm"])), D.get("shadow_k", .3) * up * smooth(R * .95, R * .15, d) * (pp[:, 1] > c[1]))
        lw = D.get("liner", .0022)
        cc = mix(cc, rgb(D.get("liner_col", "2a1710")), D.get("liner_k", .8) * smooth(lw * (1.7 + D.get("liner_up", 0) * up), lw * .5, d) * (.25 + .75 * up))
        inside = np.linalg.norm(pp - c, axis=1) < R * D.get("lid_in", 1.0)
        cc[inside] = mix(np.broadcast_to(rgb(D.get("lid_col", "8c4a40")) * .8, cc[inside].shape), rgb(D.get("liner_col", "2a1710")), D.get("lid_dark", 0) * up[inside])
        col[near] = cc
    col = D["extra"](h, D, col, P, N, q) if D.get("extra") else col
    if D.get("stubble"):
        z = stubble_zone(q, lip)
        if D.get("stubble_nose"): y0, w = D["stubble_nose"]; z = z * (1 - smooth(y0 - .06, y0 + .04, q[..., 1]) * smooth(w + .12, w - .04, np.abs(q[..., 0])))    # the nose stays clean
        n = nd.gaussian_filter(np.random.default_rng(3).random(P.shape[:2]).astype(np.float32), .8)
        n = (n - n.mean()) / n.std()
        col = mix(col, rgb(D["stubble_col"]), z * D["stubble"] * np.clip(.55 + .24 * n, 0, 1))
    if D.get("scalp"):
        col = mix(col, rgb(D["scalp"]), D.get("scalp_k", .9) * D["scalp_zone"](h, P))
    col = mix(rgb("5e1f1e") * np.ones_like(col), col, main.astype(float))
    # nails: the finger tips' back side
    ao = mix(ao[..., None], np.ones(ao.shape + (1,)), .85 * np.clip(1.4 * blob(.3, -.95, .5, .35), 0, 1))[..., 0]
    col = col * mix(np.ones_like(col), np.broadcast_to(warm / np.maximum(base, .05) * .8, col.shape), np.clip(1 - ao, 0, 1) * D.get("ao", .75))
    return np.clip(col, 0, 1), None


def stubble_zone(q, lip):
    X, Y, Z = np.abs(q[..., 0]), q[..., 1], q[..., 2]
    jaw = smooth(-.55, -.95, Y + .25 * smooth(.3, .8, X) * -1 + .1) * smooth(-2.2, -1.75, Y)
    lim = -.95 + 1.0 * smooth(.75, 1.15, X)
    side = smooth(.55, .85, X) * smooth(lim + .22, lim - .22, Y) * smooth(1.45, 1.15, X) * smooth(-1.3, -.9, Z)
    must = np.exp(-(X / .5) ** 4) * smooth(-.62, -.72, Y) * smooth(-1.1, -.95, Y)
    z = np.clip(np.maximum(np.maximum(jaw, side * .9), must) * smooth(-1.7, -.9, Z), 0, 1)
    return z * (1 - np.clip(lip * 1.3, 0, 1))


def eyes(h, D, seg=24, size=1024):
    """Two balls with a painted iris. One texture for both, the light glint is painted at the same side."""
    V, F, U, W = [], [], [], []
    th = np.r_[np.linspace(0, .75, 7), np.linspace(.92, 1.9, 5)]
    n = 0
    for sd in "lr":
        c, R = h.ball[sd]
        for i, t in enumerate(th):
            # the gaze starts slightly inwards, as if looking at something near
            for a in np.arange(seg) * 2 * np.pi / seg:
                bulge = 1 + .035 * np.exp(-(t / .42) ** 4)
                V.append(c + R * bulge * np.array([np.cos(a) * np.sin(t), np.sin(a) * np.sin(t), np.cos(t)]))
                r = t / 2.0 * .49
                U.append((.5 + r * np.cos(a), .5 + r * np.sin(a)))
        F += geo.grid(len(th), seg, True, n)
        w = np.zeros((len(th) * seg, len(h.names))); w[:, h.names.index("eye_" + sd)] = 1
        W.append(w); n += len(th) * seg
    U = np.array(U)
    y, x = np.mgrid[0:size, 0:size]
    x = (x + .5) / size - .5; y = .5 - (y + .5) / size
    t = np.hypot(x, y) / .49 * 2.0; a = np.arctan2(y, x)
    ir = D.get("iris", .52)
    k = t / ir
    ca, sa = np.cos(a), np.sin(a)
    fib = fbm(np.stack([ca * 9, sa * 9, k * 1.2], -1), 4, 2) + .6 * noise(np.stack([ca * 26, sa * 26, k * .8], -1), 9)
    dark, mid, hi = (rgb(c) for c in D["eye"])
    col = mix(np.broadcast_to(dark, (size, size, 3)), mid, smooth(1.0, .62, k + fib * .07))
    col = mix(col, hi, smooth(.85, .5, k + fib * .16) * (D.get("iris_top", .55) + (1 - D.get("iris_top", .55)) * smooth(.35, -.5, y / (ir * .245))) * .9)
    col = col * (1 + fib * .16)[..., None]
    col = mix(col, dark * .35, smooth(D.get("ring", .82), .97, k))
    col = mix(col, col * .55, smooth(.0, .9, y / (ir * .245)) * D.get("lid_shade", .75))  # the lid's shade on the upper iris
    pu = D.get("pupil", .42)
    col = mix(col, rgb("060405"), smooth(pu + .05, pu - .03, k + fib * .02))
    white = mix(np.broadcast_to(rgb("f4f1ee"), col.shape), rgb("d9b9b0"), smooth(ir * 1.6, 1.35, t) * .7)
    white = mix(white, white * .74, smooth(.02, .16, y) * D.get("white_shade", .6))
    col = mix(col, white, smooth(.97, 1.03, k))
    g = ir * .245
    for gx, gy, gr, gk in D.get("glint", ((-.34, .42, .21, 1), (.36, -.4, .09, .75))):
        col = mix(col, rgb("ffffff"), gk * smooth(gr * 1.15, gr * .85, np.hypot(x / g - gx, y / g - gy)))
    F = [f[::-1] for f in F]
    return Part("eyes", V, F, [U[f] for f in F], np.concatenate(W), {}, dict(color=np.clip(col, 0, 1), rough=D.get("eye_rough", .12), spec=.6))


def follow(h, i, w, extra=None):
    return {m: (d[i] * w[..., None]).sum(1) + (extra or {}).get(m, 0) for m, d in h.md.items()}


def strands(w, hgt, seed, n, lean=0.0, lo=.35, hi=1.0, thick=1.6, curve=0.0, taper=True):
    """Alpha of many hairs growing upwards from the bottom edge."""
    r = np.random.default_rng(seed)
    S = 3
    im = Image.new("L", (w * S, hgt * S), 0); d = ImageDraw.Draw(im)
    for k in range(n):
        x = r.random() * w; L = hgt * r.uniform(lo, hi)
        a = lean + r.normal(0, .12)
        pts = [(x + a * t * L + curve * L * t * t, hgt - t * L) for t in np.linspace(0, 1, 9)]
        for i in range(8):
            q = thick * S * ((1 - i / 8.5) if taper else 1)
            d.line([(pts[i][0] * S, pts[i][1] * S), (pts[i + 1][0] * S, pts[i + 1][1] * S)], fill=255, width=max(1, int(q)))
    return np.asarray(im.resize((w, hgt), Image.LANCZOS), float) / 255


def spikes(n, base, seed=2):
    """Thick drawn lashes: a solid line at the root and pointed tufts. Upper lashes in the top half, lower in the bottom half."""
    S = 2
    im = Image.new("L", (1024 * S, 512 * S), 0); d = ImageDraw.Draw(im)
    r = np.random.default_rng(seed)
    for k, (y0, h, b) in enumerate(((256, 256, base), (512, 256, .1))):
        top = [(x, y0 - 256 * b * (.35 + .65 * smooth(0, .75 * 1024, x)) * smooth(1040, 900, x) - 3) for x in range(0, 1025, 16)]
        if k == 0: d.polygon([(x * S, y * S) for x, y in [(0, y0)] + top + [(1024, y0)]], fill=255)
        for i in range(n[k]):
            x = 1024 * (.16 + .8 * (i + r.uniform(-.2, .2)) / n[k]) if k == 0 else 1024 * (.35 + .6 * (i + r.uniform(-.3, .3)) / n[k])
            L = h * r.uniform(.75, 1) * (.55 + .45 * smooth(100, 700, x)); w = 62 if k == 0 else 20; lean = 50 if k == 0 else 25
            q = np.linspace(0, 1, 8)
            c = np.stack([x + lean * q ** 1.7, y0 - L * q], 1); hw = w / 2 * (1 - q) ** .8
            p = [(a - b2, y) for (a, y), b2 in zip(c, hw)] + [(a + b2, y) for (a, y), b2 in zip(c[::-1], hw[::-1])]
            d.polygon([(a * S, y * S) for a, y in p], fill=255)
    return np.asarray(im.resize((1024, 512), Image.LANCZOS), float) / 255


def lashes(h, D):
    """Upper and lower lash strips with cut-out hairs. Texture: top half upper lashes, bottom half lower ones."""
    V, F, U, B, tip = [], [], [], [], []
    n = 0
    L = D.get("lash", 1.0)
    rad = {}
    for sd in "lr":
        r = h.rims[sd]; c, R = h.ball[sd]
        N = len(r)
        sg = 1 if sd == "l" else -1
        # corners are the points furthest inwards and outwards
        out_i = int(np.argmax(r[:, 0] * sg)); in_i = int(np.argmin(r[:, 0] * sg))
        def arc(a, b, up, m):
            step = 1 if (r[(a + 3) % N, 1] > r[a, 1]) == up else -1
            q = [a]
            while q[-1] != b: q.append((q[-1] + step) % N)
            p = geo_smooth(r[q], 3)
            t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
            return np.stack([np.interp(np.linspace(0, t[-1], m), t, p[:, k]) for k in range(3)], 1)
        for up, m, ln in ((True, 15, .44 * L), (False, 11, D.get("lash_low", .16) * L)):
            p = arc(in_i, out_i, up, m)
            s = np.linspace(0, 1, m)
            out = (p - c) / np.linalg.norm(p - c, axis=1, keepdims=True)
            side = np.array([sg, 0, 0])
            y = np.array([0, 1.0 if up else -1.0, 0])
            le = ln * R * (.45 + .75 * smooth(0, .8, s) - .12 * smooth(.85, 1, s))[:, None]
            d1 = out * .9 + y * .35 + side * (s[:, None] - .35) * .55
            d2 = out * .35 + y * .95 + side * (s[:, None] - .3) * .8
            rows = [p - out * R * .02, p + d1 * le * .5, p + d1 * le * .5 + d2 * le * .62]
            i, w = h.bind(p, 3)
            for k, q in enumerate(rows):
                V.append(q); B.append((i, w))
                U += [(.02 + .96 * a, (.5 if up else 0) + (.02 + .46 * k / 2) * (1 if up else 1)) for a in s]
                tip.append((k / 2) * le * (1 if up else 0))
            F += geo.grid(3, m, False, n); n += 3 * m
    V = np.concatenate(V); U = np.array(U); i = np.concatenate([b[0] for b in B]); w = np.concatenate([b[1] for b in B])
    tip = np.concatenate(tip)[:, 0]
    ex = {}
    for m, sg in (("blink_l", 1), ("blink_r", -1)):
        e = np.zeros_like(V); k = V[:, 0] * sg > 0
        e[k, 1] = -tip[k] * 1.5; e[k, 2] = tip[k] * .1 + D.get("lash_shut", 0) * (U[k, 1] >= .5)
        ex[m] = e
    a = D["lash_draw"]() if "lash_draw" in D else spikes(D.get("lash_spikes", (10, 7)), D.get("lash_base", .5))
    col = np.broadcast_to(rgb(D.get("lash_col", "1c100c")), (512, 1024, 3))
    W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1
    return Part("lashes", V, F, [U[f] for f in F], W, follow(h, i, w, ex), dict(color=col, alpha=a, rough=.7, double=True))


def geo_smooth(p, it):
    p = p.copy()
    for _ in range(it): p[1:-1] = .5 * p[1:-1] + .25 * (p[2:] + p[:-2])
    return p


def brows(h, D):
    """Two arched strips just above the skin."""
    s = h.J["l-eye"][0] - h.J["r-eye"][0]
    mid = (h.J["l-eye"] + h.J["r-eye"]) / 2
    b = D["brow"]  # points (x, y, half width) from the nose outwards, in eye distances
    m = 13
    V, F, U = [], [], []
    n = 0
    for sg in (1, -1):
        t = np.linspace(0, 1, m); k = np.linspace(0, 1, len(b["pts"]))
        from scipy.interpolate import PchipInterpolator as PI
        c = PI(k, np.array(b["pts"]))(t)
        d = np.gradient(c[:, :2], axis=0); d /= np.linalg.norm(d, axis=1, keepdims=True)
        nn = np.stack([-d[:, 1], d[:, 0]], 1)
        for j, o in enumerate((-1, 0, 1)):
            q = c[:, :2] + nn * c[:, 2:3] * o
            V.append(onto_face(h, mid[0] + sg * q[:, 0] * s, mid[1] + q[:, 1] * s, (.0012 + b.get("lift", .0016) * (o == 0))))
            U += [(.01 + .98 * a, .02 + .48 * (j)) for a in t]
        g = geo.grid(3, m, False, n)
        F += g if sg > 0 else [f[::-1] for f in g]
        n += 3 * m
    V = np.concatenate(V); U = np.array(U)
    i, w = h.bind(V, 6)
    r = np.random.default_rng(5)
    S = 2; im = Image.new("L", (1024 * S, 256 * S), 0); dr = ImageDraw.Draw(im)
    tone = np.zeros((256, 1024))
    for k in range(b.get("n", 520)):
        x = r.random() ** .9; y0 = r.uniform(.12, .8) if x > .06 else r.uniform(.3, .7)
        L = r.uniform(.05, .11); ang = np.interp(x, [0, .15, .5, 1], [1.25, .85, .35, -.05]) + r.normal(0, .13)
        ed = (1 - abs(y0 * 2 - 1) ** 2)
        if r.random() > ed + .35: continue
        p = [(x + np.cos(ang) * L * q * .8, y0 + np.sin(ang) * L * q * 3.2 - .25 * (y0 - .5) * q * x) for q in np.linspace(0, 1, 6)]
        for z in range(5):
            dr.line([(p[z][0] * 1024 * S, (1 - p[z][1]) * 256 * S), (p[z + 1][0] * 1024 * S, (1 - p[z + 1][1]) * 256 * S)],
                    fill=255, width=int(b.get("hair", 7) * S * (1 - z / 6)))
    a = np.asarray(im.resize((1024, 256), Image.LANCZOS), float) / 255
    y, x = np.mgrid[0:256, 0:1024]
    e = np.abs(y / 256 - .5) * 2
    core = smooth(.62, .4, e + .25 * noise(np.stack([x * .03, y * .008, 0 * x], -1), 3)) * smooth(25, b.get("soft", 70), x) * smooth(1015, 930, x)
    a = np.maximum(a, core * b.get("core", 1))
    f = fbm(np.stack([x * .012, y * .05, 0 * x], -1), 3, 4)
    col = np.clip(rgb(b["col"]) * (1 + .18 * f[..., None] + .12 * noise(np.stack([x * .02 + y * .12, y * .1 - x * .05, 0 * x], -1), 8)[..., None]), 0, 1)
    W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1
    return Part("brows", V, F, [U[q] for q in F], W, follow(h, i, w), dict(color=col, alpha=a, rough=.75, double=True))


def inside(h, skin_v, p, c, gap=.0035, deep=.012):
    """Pulls mouth parts back under the skin where a wide open jaw would push them through."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(skin_v.tolist(), h.bodyF); p = p.copy()
    for i, q in enumerate(p):
        d = q - c; r = np.linalg.norm(d); d = d / r
        hit = t.ray_cast((c + d * .1).tolist(), (-d).tolist(), .1)[0]
        if hit is None: continue
        s = np.linalg.norm(np.array(hit) - c)
        if r - deep < s < r + gap: p[i] = c + d * (s - gap)
    return p


MIXED = ("laugh", 1), ("surprise", 1), ("angry", 1), ("smile", .8)


def out_of_chin(h, p, other, u, gap=.0025):
    """How far teeth have to go back when another expression comes on top of the open jaw, so that they stay behind the chin."""
    from mathutils.bvhtree import BVHTree
    v = h.v + h.md[other] * u + h.md["jaw_open"]; t = BVHTree.FromPolygons(v.tolist(), h.bodyF); d = np.zeros(len(p))
    for i, q in enumerate(p):
        hit, n = t.ray_cast((q + [0, 0, .1]).tolist(), (0, 0, -1), .2)[:2]
        if hit is not None and n[2] > .2 and -gap < q[2] - hit[2] < .022: d[i] = q[2] - hit[2] + gap
    return d


def under_chin(h, p, other, u):
    """How many points of teeth and tongue hang below the chin, in front of the throat."""
    from mathutils.bvhtree import BVHTree
    tree = lambda v: BVHTree.FromPolygons(v.tolist(), h.bodyF)
    if not hasattr(h, "outer"):    # faces with nothing in front of them
        r = tree(h.v); h.outer = [r.ray_cast((c + [0, 0, .0005]).tolist(), (0, 0, 1), .2)[0] is None for c in (h.v[f].mean(0) for f in h.bodyF)]
    t = tree(h.v + h.md[other] * u + h.md["jaw_open"]); k = 0
    for q in p:
        a, _, f, _ = t.ray_cast((q + [0, 0, .1]).tolist(), (0, 0, -1), .2)
        k += a is not None and h.outer[f] and .0005 < q[2] - a[2] < .04
    return k


EDGES = np.array([-88, -70, -56, -43, -31.5, -20.5, -10.2, 0, 10.2, 20.5, 31.5, 43, 56, 70, 88.0])    # between the teeth


def mouth(h, D={}):
    """Two clean arches of teeth, gums and a tongue. They follow the CC0 teeth and tongue through the morphs."""
    a = mh.asset("teeth", "teeth_base"); v = mh.fit(a, h.v); tg = mh.asset("tongue", "tongue01"); tv = mh.fit(tg, h.v)
    op = mh.fit(a, h.v + h.md["jaw_open"]) - v
    low = np.linalg.norm(op, axis=1) > .35 * np.linalg.norm(op, axis=1).max()
    V, F, U, B, n = [], [], [], [], 0
    m = D.get("teeth_n", 27)
    for lower in (0, 1):
        q = v[low if lower else ~low]; src = np.where(low if lower else ~low)[0]
        c = np.array([0, 0, q[:, 2].min() + .1 * np.ptp(q[:, 2])]); az = np.linspace(-1, 1, m) * D.get("arch", 70)
        A = np.degrees(np.arctan2(q[:, 0], q[:, 2] - c[2])); rad = np.hypot(q[:, 0], q[:, 2] - c[2])
        r = np.array([np.percentile(rad[np.abs(A - x) < 14], 88) for x in az]); r = nd.gaussian_filter1d(r, 1.6, mode="nearest"); r = (r + r[::-1]) / 2
        front = np.abs(A) < 40; y0, y1 = np.percentile(q[front, 1], [3, 97]); s = 1 if not lower else -1
        r = r * (1 - .12 * (np.abs(az) / 88) ** 2)
        r = r * (1 - (1 - D.get("teeth_slim", 1)) * np.sin(np.radians(np.abs(az))) ** 2)
        if lower: y0, y1 = y0 - .008, y1 - .008
        else: y0, y1 = y0 - .003, y1 - .002
        gum, edge = (y1, y0) if not lower else (y0, y1)
        H = edge - gum
        prof = [(0, .80), (.25, .95), (.42, 1.0), (.7, 1.0), (.94, .985), (1.0, .955), (.97, .90), (.5, .84)]
        for y, k in prof:
            V.append(np.stack([np.sin(np.radians(az)) * r * k, np.full(m, gum + H * y * 1.0) + (.0012 * s + D.get("teeth_arc", 0) * (.3 if lower else 1)) * (np.abs(az) / 88) ** 2 + D.get("scallop", 0) * s * smooth(.8, 1, y) * np.exp(-(np.abs(az[:, None] - EDGES).min(1) / 1.6) ** 2), c[2] - D.get("teeth_back", 0) + np.cos(np.radians(az)) * r * k], 1))
            U += [(.01 + .48 * (x + 88) / 176, (.5 if lower else 0) + .01 + .48 * (.72 * y if (y, k) not in prof[6:] else .75 + .2 * (1 - y))) for x in az]
        G = geo.grid(len(prof), m, False, n); W0 = np.concatenate(V[-len(prof):])
        f = G[3 * (m - 1) + m // 2]; VV = np.concatenate(V)
        if np.cross(VV[f[1]] - VV[f[0]], VV[f[2]] - VV[f[0]])[2] < 0: G = [x[::-1] for x in G]
        F += G; n += len(prof) * m
        d, i = cKDTree(q).query(W0, 8); B.append((src[i], np.full(i.shape, 1 / 8)))
    V = np.concatenate(V); i = np.concatenate([b[0] for b in B]); w = np.concatenate([b[1] for b in B])
    y, x = np.mgrid[0:512, 0:1024] / np.array([512, 1024]).reshape(2, 1, 1)
    v0 = (1 - y) % .5 / .5 / .96; az = x / .48 * 176 - 88
    d = np.abs(az[..., None] - EDGES).min(-1)
    gl = D.get("gum", .30) + .045 * np.cos(d / 5.2 * np.pi * .5)
    c = mix(np.broadcast_to(rgb(D.get("tooth", "fbf6ec")), (512, 1024, 3)), rgb("d9cbb8"), D.get("teeth_line", .75) * smooth(1.1, .1, d) + .25 * smooth(30, 80, np.abs(az)))
    c = mix(c, rgb("d8848a"), smooth(gl + .02, gl - .02, v0)); c = mix(c, rgb("8a3b42"), smooth(.16, .0, v0) + smooth(.74, .8, v0))
    if D.get("teeth_lip"): c = c * (1 - D["teeth_lip"] * smooth(.62, .22, v0) * (v0 < .74))[..., None]    # the lip's shadow
    if D.get("teeth_shade"): c = c * (1 - D["teeth_shade"] * smooth(D.get("teeth_dark", 26), D.get("teeth_dark", 26) + 32, np.abs(az)))[..., None]
    t = rgb("d9737a") * (1 - .18 * smooth(.012, .0, np.abs(x - .75)) + .06 * noise(np.stack([x * 160, y * 160, 0 * x], -1), 2))[..., None]
    c = np.where((x > .5)[..., None], t, c)
    base = Part("t", tv, tg["f"], [tg["vt"][f] * [.48, .9] + [.51, .05] for f in tg["ft"]], np.ones((len(tv), 1)), {m2: mh.fit(tg, h.v + dd) - tv for m2, dd in h.md.items()}, {})
    tp = thin(base, .55)
    F += [[k + n for k in f] for f in tp.F]; V = np.concatenate([V, tp.v]); U = np.array(U)
    mo = {}; c0 = np.array([0, v[~low, 1].mean(), v[:, 2].min()])
    for m2, dd in h.md.items():
        e = mh.fit(a, h.v + dd) - v
        t = (e[i] * w[..., None]).sum(1)
        if D.get("firm_teeth"):    # each arch moves as one piece
            k = len(t) // 2; t = np.repeat([0 * t[0], t[k:].mean(0) * [0, 1, 1]], k, 0)
        mo[m2] = np.concatenate([t, tp.morphs[m2]])
        if m2 in ("laugh", "surprise", "jaw_open"): mo[m2] = inside(h, h.v + dd, V + mo[m2], c0) - V
    # the game adds these up; the lower teeth stay behind the chin in one piece, then too
    t = slice(len(V) - len(tp.v) - len(prof) * m, len(V) - len(tp.v))
    if max(np.sort(out_of_chin(h, V[t] + mo[o][t] * u + mo["jaw_open"][t], o, u))[-4] for o, u in MIXED) > .0035:
        left = D.get("teeth_room", .012)    # no further than behind the lip
        for o, u in MIXED:
            for _ in range(4):
                d = np.sort(out_of_chin(h, V[t] + mo[o][t] * u + mo["jaw_open"][t], o, u))[-4]; d = min(d, left); left -= d
                if d < .0004: break
                mo["jaw_open"][t] += np.array([0, .3, -1]) * d * .5; mo[o][t] += np.array([0, .3, -1]) * d * .5 / u
    low = slice(t.start, len(V))    # with the tongue
    for o, u in MIXED:
        for _ in range(16):
            if not under_chin(h, V[low] + mo[o][low] * u + mo["jaw_open"][low], o, u): break
            mo["jaw_open"][low] += [0, .0002, -.0006]; mo[o][low] += np.array([0, .0005, -.0014]) / u
    W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1
    k = sum(1 for f in F if max(f) < n)
    return Part("mouth", V, F, [U[f] for f in F[:k]] + tp.uv, W, mo, dict(color=np.clip(c, 0, 1), rough=.28))
