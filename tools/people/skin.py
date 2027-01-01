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


def needles(p, lim=.06, grow=3):
    """Needle thin triangles bend the light at one point: their long edge is turned. Edges on a uv seam stay."""
    F = [list(map(int, f)) for f in p.F]; U = [np.array(u) for u in p.uv]; n = 0
    def flat(t): a, b, c = p.v[t]; q = np.cross(b - a, c - a); l = np.linalg.norm(q); return q / (l + 1e-15), l / max((b - a) @ (b - a), (c - b) @ (c - b), (a - c) @ (a - c), 1e-15)
    for _ in range(grow):
        E = {}
        for k, f in enumerate(F):
            if len(f) == 3:
                for i in range(3): E.setdefault((f[i], f[(i + 1) % 3]), (k, i))
        done = set()
        for k, f in enumerate(F):
            if k in done or len(f) != 3 or flat(f)[1] > lim: continue
            i = int(np.argmax([np.linalg.norm(p.v[f[q]] - p.v[f[(q + 1) % 3]]) for q in range(3)])); a, b, c = f[i], f[(i + 1) % 3], f[(i + 2) % 3]
            o = E.get((b, a))
            if o is None or o[0] in done: continue
            k2, i2 = o; d = F[k2][(i2 + 2) % 3]; ua, ub, uc = U[k][i], U[k][(i + 1) % 3], U[k][(i + 2) % 3]; vb, va, ud = U[k2][i2], U[k2][(i2 + 1) % 3], U[k2][(i2 + 2) % 3]
            if c == d or np.abs(ua - va).max() > 1e-5 or np.abs(ub - vb).max() > 1e-5 or (c, d) in E or (d, c) in E: continue
            (n1, q1), (n2, q2), (n0, _) = flat([a, d, c]), flat([d, b, c]), flat(F[k2])
            if min(q1, q2) <= flat(f)[1] or min(n1 @ n0, n2 @ n0) < .5: continue
            F[k], U[k], F[k2], U[k2] = [a, d, c], np.array([ua, ud, uc]), [d, b, c], np.array([ud, ub, uc]); done |= {k, k2}; n += 1
        if not done: break
    print("NEEDLES turned", n); return Part(p.name, p.v, F, U, p.W, p.morphs, p.mat)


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


def rim(h, sd, n=64, seen=False):
    """The edge of the eye opening, found by looking out from the middle of the eyeball. Angle 0 is +X, 90 is up. `seen`: on the lids themselves, not on the ball."""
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
        if seen:
            hit = b.ray_cast(c.tolist(), d.tolist(), R * 1.6)
            if hit[0] is not None: out.append(np.array(hit[0]) + d * R * .01); continue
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
    morphs = mood_moves(h, D)
    h.md = morphs
    part = Part("skin", h.v[ids], [[mp[i] for i in f] for f in F], uv, h.W[ids], {m: x[ids] for m, x in morphs.items()},
                dict(color=col, rough=D.get("rough", .5), **({"shine": rough, "fair": D.get("fair")} if rough is not None else {})))
    return finer(part) if D.get("fine") else part


def mood_moves(h, D):
    """Offsets of every base vertex for each mood."""
    import head_a
    morphs = {}
    for m, u in MORPHS.items():
        u = {**D.get("moods", {}).get(m, u), **h.spec.get("morphs", {}).get(m, {})}
        for k, w in h.spec.get("mood", {}).items():  # the resting face counts towards the full expression
            if k in u and w > 0 and u[k] > 0: u[k] = min(u[k], max(1.05 - w, .2))
        if m in CALM:  # these replace the resting smile instead of adding to it
            for k, w in h.spec.get("mood", {}).items():
                if k.startswith("mouthSmile"): u[k] = u.get(k, 0) - w
        morphs[m] = h.morph(u)
        if D.get("keep_rest") and m not in D.get("lips", {}): morphs[m] = morphs[m] - h.morph({})    # what was drawn on the resting face stays
        if m in D.get("shape", {}):    # brushes on top of the mix, in face units
            morphs[m] = head_a.sculpt(D["shape"][m])(h.v + morphs[m]) - h.v
        if m in D.get("lips", {}):
            morphs[m] = head_a.lips(h, morphs[m], D["lips"][m])
        if D.get("soft"): morphs[m] = soften(h, morphs[m], D["soft"])
        if m in D.get("apples", {}): morphs[m] = head_a.sculpt(D["apples"][m])(h.v + morphs[m]) - h.v    # after the softening, which would take them away again
        if "smile_line" in D.get("lips", {}).get(m, {}): morphs[m] = head_a.smile_line(h, morphs[m], D["lips"][m])
        if "line_soft" in D.get("lips", {}).get(m, {}): morphs[m] = head_a.line_soft(h, morphs[m], D["lips"][m])
        if D.get("mouth_in"): morphs[m] = follow_lips(h, morphs[m], *D["mouth_in"])
        if m in D.get("mood_lids", {}): morphs[m] = head_a.sculpt([("warp", *w, 1) for w in D["mood_lids"][m]])(h.v + morphs[m]) - h.v    # last: the lids on drawn points
        if D.get("blink_fit") and m in ("blink_l", "blink_r"): morphs[m] = close_lid(h, morphs[m], m[-1], *D["blink_fit"])
    return morphs


def close_lid(h, d, sd, far, out):
    """The upper lid slides over the eyeball only as far as the lower one and stays in front of it. far: (x, part of the way), out: (x, forwards), in face units."""
    e = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; c, _ = h.ball[sd]; i = np.where(np.linalg.norm(d, axis=1) > 1e-5)[0]
    x = (h.v[i, 0] - e[0]) / s * (1 if sd == "l" else -1); k = np.interp(x, *np.transpose(far))[:, None]; a = h.v[i] - c; b = a + d[i]; r0, r1 = (np.linalg.norm(q, axis=1, keepdims=True) for q in (a, b))
    q = a + k * (b - a); q *= (r0 + k * (r1 - r0)) / np.linalg.norm(q, axis=1, keepdims=True)
    q[:, 2] += np.interp(x, *np.transpose(out)) * s * np.clip(-d[i, 1] / s / .22, 0, 1) ** 2
    d = d.copy(); d[i] = q - a
    return d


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


def follow_lips(h, d, back, it, side=0.0):
    """The inside of the mouth goes along with the lips smoothly, so no point of it sticks out over the teeth."""
    if not hasattr(h, "mouth_bag"):
        e = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; v = h.v[:13380]; q = (v - e) / s; b = h.bvh(); used = np.zeros(13380, bool); used[np.unique(np.concatenate(h.bodyF))] = True
        near = np.where(used & (np.abs(q[:, 0]) < .7) & (q[:, 1] < -.6) & (q[:, 1] > -1.8) & (q[:, 2] > -1.4))[0]
        h.mouth_bag = np.array([i for i in near if b.ray_cast((v[i] + [0, 0, 5e-4]).tolist(), (0, 0, 1))[0] is not None], int); h.mouth_lap = geo.lap(h.bodyF, 13380)[h.mouth_bag]; h.mouth_k = smooth(.12, .22, np.abs(q[h.mouth_bag, 0]))[:, None]; h.mouth_k *= (np.abs(h.lip_at[0][h.mouth_bag, :1] - 1863) > 6) if hasattr(h, "lip_at") else 1    # the edge of the opening stays as drawn
    I = h.mouth_bag; a = d[:13380].copy()
    for _ in range(it): a[I] += h.mouth_k * (h.mouth_lap @ a - a[I])
    k = np.clip(np.linalg.norm(a[I], axis=1) / .006, 0, 1); a[I, 2] -= back * k
    if side: a[I, 0] -= side * k * np.sign(h.v[I, 0]) * h.mouth_k[:, 0]    # nor through the cheek beside the corner
    d = d.copy(); d[:13380] = a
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
    col = mix(col, rgb(D["blush"]), D.get("blush_k", .45) * blob(*D.get("blush_at", (.68, -.52, .33, .25))))
    col = mix(col, rgb(D["blush"]), D.get("nose_k", .25) * blob(0, -.52, .2, .13))
    col = mix(col, warm, D.get("lid_warm", .35) * blob(.5, -.02, .42, .2) + .3 * smooth(.95, 1.25, X) * smooth(-.9, -.2, Y) * smooth(.6, .1, Y) + .25 * blob(0, -1.3, .25, .08))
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
    if D.get("mottle"):    # living skin is never one flat tone: broad rosy and golden drifts, fine grain
        a1 = fbm(P * 75, 5, 3)[..., None] - .5; a2 = noise(P * 620, 11)[..., None] - .5; col = np.clip(col * (1 + D["mottle"] * (a1 * np.array([.10, .24, .22]) + a2 * np.array([.05, .09, .09]))), 0, 1)
    if D.get("freckles"):
        n = noise(P * 420, 7); z = smooth(.62, .8, n) * (blob(.45, -.4, .5, .25) + blob(0, -.35, .3, .2))
        col = mix(col, col * [.78, .62, .5], np.clip(z * D["freckles"], 0, .8))
    if D.get("relief"):    # the shape painted a little stronger: light where the face comes forward, deeper towards its edges
        k = D["relief"]; edge = smooth(.52, 1.05, X) * smooth(1.25, .55, Y) * smooth(-2.0, -1.2, Y) * smooth(-1.5, -.6, Z) + .4 * smooth(-1.25, -1.75, Y) * smooth(.15, .6, X) * smooth(-1.0, -.3, Z); col = col * (1 - k * D.get("edge", .34) * np.clip(edge, 0, 1))[..., None]
        up = D.get("brow_glow", .9) * blob(0, .70, .42, .28) + .8 * blob(0, -.15, .085, .42) + .7 * blob(0, -.50, .13, .10) + .9 * blob(.60, -.33, .24, .13) + .7 * blob(0, -1.47, .20, .13) + 1.1 * blob(.50, .20, .30, .085); col = mix(col, rgb(D["glow"]), k * .42 * np.clip(up, 0, 1))
    if D.get("planes"):    # soft make-up: light where a face catches it, a breath of shade beside the nose and at the temples
        k = D["planes"]; low = .7 * blob(.98, .45, .16, .40) + .45 * blob(.205, -.22, .055, .30) + .5 * blob(0, -1.30, .20, .05); col = col * (1 - k * .20 * np.clip(low, 0, 1))[..., None]
        top = .5 * blob(0, .62, .34, .30) + .95 * blob(0, -.10, .060, .40) + .8 * blob(0, -.47, .11, .08) + .95 * blob(.44, -.30, .22, .11) + .8 * blob(.70, -.36, .17, .12) + .6 * blob(0, -1.50, .16, .10); col = mix(col, rgb(D["planes_light"]), k * .46 * np.clip(top, 0, 1))
    if D.get("lip_corner"):    # the soft hollow where the lips meet
        c, x0, y0, rx, ry, k = D["lip_corner"]; col = mix(col, rgb(c), k * blob(x0, y0, rx, ry))
    if D.get("contour"):    # soft bronze under the cheekbone, along the jaw and at the temples: the oval of the face
        col = mix(col, rgb(D["contour"][0]), D["contour"][1] * np.clip(.9 * blob(.86, -.62, .20, .20) + .9 * blob(.70, -1.18, .26, .20) + .8 * blob(.98, .38, .18, .40) + .5 * blob(.45, .98, .60, .14) + (D["contour"] + (.45,))[2] * blob(.20, -.26, .055, .26) + .55 * blob(0, -1.27, .22, .05), 0, 1))
    # lips from the makeup mask
    a, b2 = (tex_at(mh.PACK + "skins/" + n, O) for n in (
        "toigo_light_skin_female_bronze_with_makeup/young_lightskinned_female_diffuse6.png", "toigo_light_skin_female_bronze/young_lightskinned_female_diffuse_Bronze.png"))
    px, py = O[..., 0] * 2048, (1 - O[..., 1]) * 2048
    lip = smooth(.36, .5, np.abs(a - b2).sum(-1)) * (np.abs(px - 1863) < 55) * (np.abs(py - 1058) < 62)
    lip = nd.gaussian_filter(lip.astype(np.float32), D.get("lip_soft", 1.5))
    h.lip = lip
    lc = mix(np.broadcast_to(rgb(D["lip"]), P.shape), rgb(D["lip"]) * .72, .8 * np.exp(-((px - 1863 - D.get("lipline", 0)) / 7) ** 2))
    lc = mix(lc, np.clip(rgb(D["lip"]) * 1.25 + .05 + D.get("lip_sheen", 0), 0, 1), .5 * np.exp(-((px - 1882) / 8) ** 2) * smooth(45, 5, np.abs(py - 1058)))
    if D.get("lip_up"): lc = mix(lc, rgb(D["lip_up"]), .9 * smooth(1866, 1859, px))
    if D.get("lip_rim"): lc = mix(lc, rgb(D["lip_rim"]), .75 * np.clip(smooth(.72, 1.0, np.hypot((px - 1863) / 31, (py - 1058) / 47)), 0, 1) * smooth(44, 30, np.abs(py - 1058)) + .35 * np.exp(-((px - 1865) / 4) ** 2) * smooth(44, 34, np.abs(py - 1058)))    # a deeper outline, rose inside
    if D.get("lip_deep"):    # toward the corners the inner side of the lips falls into the shade of the mouth (colour, from, to, how much)
        c, t0, t1, k, *w = D["lip_deep"]; w0, w1 = w or (.62, .22); lc = mix(lc, rgb(c), k * smooth(t0, t1, np.abs(py - 1058) / 47) * smooth(w0, w1, np.abs(px - 1863) / (31 * np.sqrt(np.maximum(1 - np.minimum(np.abs(py - 1058) / 47, .98) ** 2.6, .02)))))
    if D.get("lip_inside"):    # the inner side of the lower lip, seen when the mouth opens, darkens toward the corners (colour, how much, full to, gone at, from, to)
        c, k, q0, q1, t0, t1 = D["lip_inside"]; lc = mix(lc, rgb(c), k * smooth(1856, 1862, px) * smooth(1863 + q1, 1863 + q0, px) * smooth(t0, t1, np.abs(py - 1058) / 47))
    if D.get("lip_rose"): lc = mix(lc, rgb(D["lip_rose"]), .80 * np.exp(-((px - 1877) / 9) ** 2) * smooth(34, 8, np.abs(py - 1058)))    # rose in the middle of the lower lip
    if D.get("lip_shine"):    # gloss: broken light on the lower lip, a fine line along the bow
        br = .55 + .45 * noise(np.stack([py * .22, px * .05, 0 * px], -1), 6); lc = mix(lc, np.array([1, .86, .82]), D["lip_shine"] * np.clip(np.exp(-((px - 1877) / 3.2) ** 2) * smooth(D.get("gloss_wide", 30), 6, np.abs(py - 1056)) * br + D.get("bow_shine", .9) * .39 * np.exp(-((px - 1846) / 2.5) ** 2) * smooth(26, 8, np.abs(py - 1058)), 0, 1))
    if D.get("lip_bow"): lc = lc * (1 - D["lip_bow"] * np.exp(-((px - 1840) / 9) ** 2 - ((py - 1058) / 16) ** 2))[..., None]    # no pale spot in the bow
    col = mix(col, lc, lip * D.get("lip_k", .85) * (smooth(48, 39, np.abs(py - 1058)) if D.get("lip_bow") else 1))
    if D.get("wing"):    # a fine dark line that runs out from the corner of the eye
        for a1, b1, c1, d1, w1 in ((.60, .035, .735, .022, .016), (.72, .018, .845, .075, .014)):
            t = np.clip(((X - a1) * (c1 - a1) + (Y - b1) * (d1 - b1)) / ((c1 - a1) ** 2 + (d1 - b1) ** 2), 0, 1); e = np.hypot(X - a1 - t * (c1 - a1), Y - b1 - t * (d1 - b1)); w1 = w1 * (1 - .75 * t * (a1 > .7)); col = mix(col, rgb("120a07"), D["wing"] * smooth(w1 * 1.5, w1 * .5, e) * front)
    if D.get("lid_light"): col = mix(col, rgb(D["light"]), D["lid_light"] * np.clip(1.2 * blob(.48, .14, .36, .10), 0, 1))    # open lids
    if D.get("inner_light"): col = mix(col, rgb(D["inner_light"][0]), D["inner_light"][1] * np.clip(1.2 * blob(.235, .075, .10, .11), 0, 1))    # light powder beside the bridge
    if D.get("smoky"): col = mix(col, rgb(D["smoky"][0]), D["smoky"][1] * np.clip(1.3 * blob(.70, .135, .17, .085) + .6 * blob(.50, .165, .20, .05), 0, 1))    # evening shade, deepest over the outer corner
    if D.get("nostril"): col = mix(col, rgb("1c0d08"), D["nostril"] * np.clip(1.5 * blob(.135, -.655, .075, .045), 0, 1) * smooth(-.25, -.65, N[..., 1]))
    if D.get("nostril_at"): x0, y0, rx, ry, k = D["nostril_at"]; col = mix(col, rgb("4a211a"), k * np.exp(-(((X - x0 - .25 * (Y - y0)) / rx) ** 2 + ((Y - y0) / ry) ** 2) ** 2) * front)    # the opening, with a soft edge
    if D.get("nostril_in"): col = mix(col, rgb("5a2a20"), D["nostril_in"] * np.clip(1.5 * blob(.135, -.63, .085, .075), 0, 1) * smooth(*D.get("nostril_ao", (.62, .30)), ao))    # no light inside
    if D.get("wing_warm"): col = mix(col, rgb(D["wing_warm"][0]), D["wing_warm"][1] * np.clip(1.4 * blob(.215, -.46, .085, .20), 0, 1))    # the groove beside the wing stays warm
    if D.get("nose_under"): col = mix(col, rgb(D["nose_under"][0]), D["nose_under"][1] * np.clip(1.6 * blob(.16, -.64, .16, .07) + blob(0, -.68, .10, .06), 0, 1) * smooth(-.05, -.45, N[..., 1]))
    # eyes: liner, lid colour and a soft crease
    for sd in "lr":
        r = rim(h, sd, 96, D.get("rim_seen", False))
        h.rims = getattr(h, "rims", {}); h.rims[sd] = r
        c, R = h.ball[sd]
        near = np.linalg.norm(P - c, axis=-1) < R * 2.6
        pp = P[near]
        d, i = cKDTree(r).query(pp)
        up = smooth(-.15, .25, np.sin(i / 96 * 2 * np.pi))
        cc = col[near]
        cc = mix(cc, rgb(D.get("shadow", D["warm"])), D.get("shadow_k", .3) * up * smooth(R * .95, R * .15, d) * (pp[:, 1] > c[1]))
        bare = cc; lw = D.get("liner", .0022)
        cc = mix(cc, rgb(D.get("liner_col", "2a1710")), D.get("liner_k", .8) * (smooth(D["liner_end"] + .03, D["liner_end"], X[near]) if "liner_end" in D else 1) * smooth(lw * (1.7 + D.get("liner_up", 0) * up), lw * .5, d) * (.25 + .75 * up))
        if D.get("lower_liner"):    # soft kohl under the eye, strongest outside
            k, w1, f1 = D["lower_liner"]; cc = mix(cc, rgb(f1), k * (1 - up) * smooth(w1, 0, d) * (.45 + .55 * smooth(.36, .60, X[near])))
        if D.get("fold"):    # the fold of the upper lid: a soft line, the lid below it a little lighter
            k, far, f0 = D["fold"]; cc = mix(cc, np.clip(cc * 1.16, 0, 1), k * .7 * up * smooth(.1 * far, .4 * far, d) * smooth(far, .7 * far, d)); cc = mix(cc, rgb(f0), k * up * np.exp(-((d - far) / (D.get("fold_wide", .16) * far)) ** 2))
        if D.get("lid_satin"): cc = mix(cc, rgb(D["lid_satin"][0]), D["lid_satin"][1] * up * smooth(.0006, .0022, d) * smooth(.0125, .006, d) * (pp[:, 1] > c[1]))
        if D.get("lash_line"):    # the soft dark root of the lashes along the whole lid, over the powder
            lw, k = D["lash_line"]; cc = mix(cc, rgb(D.get("lash_col", "1c100c")), k * up * smooth(lw * 1.6, lw * .55, d)); f0 = D["fold"]; cc = mix(cc, rgb(f0[2]), f0[0] * up * np.exp(-((d - f0[1]) / (.22 * f0[1])) ** 2) * (pp[:, 1] > c[1]))
        if D.get("corner_bare"): cc = mix(bare, cc, smooth(D["corner_bare"][0], D["corner_bare"][1], np.abs(X[near])))    # no paint in the inner corner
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
    if D.get("hair_shadow"):    # the soft shade the hair lays on the brow and the sides of the face: (colour, strength, lower by, softness)
        col = col * (1 - np.clip(D["hair_shadow"][1] * np.maximum(D["shade_zone"](h, P), .6 * smooth(.84, 1.12, np.abs(X)) * smooth(-1.5, -1.1, Y)), 0, 1)[..., None] * (1 - rgb(D["hair_shadow"][0])))
    if D.get("scalp"):
        col = mix(col, rgb(D["scalp"]), D.get("scalp_k", .9) * D["scalp_zone"](h, P))
    col = mix(rgb(D.get("inner_col", "5e1f1e")) * np.ones_like(col), col, main.astype(float))
    if D.get("mouth_col"): col = np.where((~main & (Y < -.7))[..., None], rgb(D["mouth_col"]), col)
    if D.get("socket"): col = np.where((~main & (np.linalg.norm(np.stack([X - .5, Y, Z * .4], -1), axis=-1) < .42))[..., None], rgb(D["socket"]), col)    # the corners of the eye
    # nails: the finger tips' back side
    ao = mix(ao[..., None], np.ones(ao.shape + (1,)), .85 * np.clip(1.4 * blob(.3, -.95, .5, .35) + D.get("wing_open", 0) * blob(.35, -.54, .13, .17) + (1.2 * blob(.5, .16, .42, .20) if D.get("lids_open") or D.get("relief") else 0), 0, 1))[..., 0]
    col = col * mix(np.ones_like(col), np.broadcast_to(warm / np.maximum(base, .05) * .8, col.shape), np.clip(1 - ao, 0, 1) * D.get("ao", .75))
    sh = None
    if D.get("satin"):    # rough values: skin, where it shines, upper lip, lower lip
        a, b1, c1, d1 = D["satin"]; k = np.clip(blob(0, -.25, .10, .42) + D.get("tip_shine", .9) * (blob(0, -.52, .17, .12) if "tip_shine" not in D else blob(0, -.50, .24, .17)) + .6 * blob(0, .72, .62, .30) + (.45 * blob(.84, -.50, .20, .12) if "edge" not in D else .75 * blob(.68, -.34, .26, .13)) + .7 * blob(0, -1.46, .24, .12) + D.get("bow_shine", .9) * blob(0, -.755, .14, .04), 0, 1)
        sh = a + (b1 - a) * k + .03 * fbm(P * 260, 2, 5) + .10 * np.clip(blob(.5, .02, .36, .16), 0, 1); sh = mix(sh[..., None], np.where(px < 1862, c1, d1)[..., None], np.clip(lip, 0, 1))[..., 0]; sh = sh + (D["corner_matte"] * np.clip(lip * smooth(26, 38, np.abs(py - 1058)) + .8 * (1 - main) + 1.6 * blob(0, -.80, .12, .08), 0, 1.6) if "corner_matte" in D else 0) + D.get("edge_matte", 0) * np.clip(smooth(.62, .95, X) * smooth(.3, -.2, Y) + smooth(-1.38, -1.62, Y) + smooth(.35, .7, X) * smooth(-1.0, -1.3, Y), 0, 1) * (1 - np.clip(lip, 0, 1)); sh = np.clip(sh, .08, 1)[::4, ::4]
    if D.get("under_cool"):    # skin that faces the lawn takes less of its yellow
        k = np.clip(smooth(.15, -.55, N[..., 1]) * smooth(-.40, -.60, Y) + .8 * smooth(-1.45, -1.75, Y), 0, 1) * (1 - lip); col = col * (1 + k[..., None] * (np.array(D["under_cool"]) - 1))
    if D.get("eye_rose"):    # rosier round the eyes, where the green of the lawn gathers
        k = np.clip(blob(.30, -.02, .34, .30) + .8 * blob(.52, -.24, .36, .14), 0, 1); col = col * (1 + k[..., None] * (np.array(D["eye_rose"]) - 1))
    if D.get("dim"): col = col * (1 - D["dim"] * np.clip(blob(.5, .04, .34, .20) + .8 * blob(0, -.98, .58, .30) * (1 - lip), 0, 1))[..., None]    # deeper round the eyes and the mouth
    return np.clip(col, 0, 1), sh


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
                v = np.array([np.cos(a) * np.sin(t), np.sin(a) * np.sin(t), np.cos(t)])
                if D.get("gaze_in"): g = np.radians(D["gaze_in"]) * np.sign(c[0]); v = np.array([v[0] * np.cos(g) - v[2] * np.sin(g), v[1], v[2] * np.cos(g) + v[0] * np.sin(g)])
                V.append(c + R * bulge * v)
                r = t / 2.0 * .49
                U.append((.5 + r * np.cos(a), .5 + r * np.sin(a)) if not D.get("tear") else ((.25 if sd == "l" else .75) + min(r, .245) * np.cos(a), .5 + r * np.sin(a)))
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
    white = mix(np.broadcast_to(rgb(D.get("white", "f4f1ee")), col.shape), rgb("d9b9b0"), smooth(ir * 1.6, 1.35, t) * .7)
    white = mix(white, white * .74, smooth(*D.get("white_at", (.02, .16)), y) * D.get("white_shade", .6))
    if D.get("white_side"): white = mix(white, white * rgb(D["white_side"][1]) * 1.5, D["white_side"][0] * smooth(.11, .25, np.abs(x)))    # rounder: darker to the corners
    col = mix(col, white, smooth(.97, 1.03, k))
    g = ir * .245; e = D.get("glint_soft", .15)
    for gx, gy, gr, gk in D.get("glint", ((-.34, .42, .21, 1), (.36, -.4, .09, .75))):
        col = mix(col, rgb("ffffff"), gk * smooth(gr * (1 + e), gr * (1 - e), np.hypot(x / g - gx, y / g - gy)))
    if D.get("tear"):    # each eye has its own half of the picture: the small rosy corner beside the nose
        c, tx, ty, tr, tk = D["tear"]; q = size // 4
        half = lambda sg: mix(col, rgb(c), tk * smooth(tr * 1.5, tr * .5, np.hypot(sg * x - tx, (y - ty) * 1.15)))[:, q:3 * q]
        col = np.concatenate([half(-1), half(1)], 1)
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
    V, F, U, B, tip, fore = [], [], [], [], [], []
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
            le = ln * R * (.45 + .75 * smooth(0, .8, s) - .12 * smooth(.85, 1, s) + D.get("lash_out", 0) * smooth(.55, .85, s))[:, None]
            fw = D.get("lash_fwd", 0)    # out over the fold of the lid
            d1 = out * (.9 + fw) + y * (.35 - .25 * fw) + side * (s[:, None] - .35) * .55 * D.get("lash_side", 1)
            d2 = out * (.35 + .7 * fw) + y * (.95 - .3 * fw) + side * (s[:, None] - .3) * .8 * D.get("lash_side", 1)
            if up and D.get("lash_up"): p = p + y * R * D["lash_up"] * np.sin(np.pi * np.clip(s * .9 + .1, 0, 1))[:, None]    # the roots on the lid, not over the white
            rows = [p - out * R * .02, p + d1 * le * .5, p + d1 * le * .5 + d2 * le * .62]
            i, w = h.bind(p, 3)
            for k, q in enumerate(rows):
                V.append(q); B.append((i, w))
                U += [(.02 + .96 * a, (.5 if up else 0) + (.02 + .46 * k / 2) * (1 if up else 1)) for a in s]
                tip.append((k / 2) * le * (1 if up else 0))
                fore.append(smooth(.1, .4, s) * (1 if up else 0))
            F += geo.grid(3, m, False, n); n += 3 * m
    V = np.concatenate(V); U = np.array(U); i = np.concatenate([b[0] for b in B]); w = np.concatenate([b[1] for b in B])
    tip = np.concatenate(tip)[:, 0]
    ex = {}
    for m, sg in (("blink_l", 1), ("blink_r", -1)):
        e = np.zeros_like(V); k = V[:, 0] * sg > 0
        down = D.get("lash_down", (1.5, .1)); e[k, 1] = -tip[k] * down[0]; e[k, 2] = tip[k] * down[1] + D.get("lash_shut", 0) * (U[k, 1] >= .5)
        if D.get("lash_fore"): e[k, 1:] += np.concatenate(fore)[k][:, None] * D["lash_fore"]    # up and forward: the roots over the edge of the lower lid, which a smile lifts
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
    if b.get("inner"): core = smooth(1.02, .10, e) * smooth(b.get("inner_at", -60), 640, x) * smooth(1018, 900, x)    # powder under the hairs, no edge
    a = np.maximum(a, core * b.get("core", 1))
    if b.get("inner"): a = a * (1 - b["inner"] * smooth(300, 10, x) * (.55 + .45 * smooth(.2, .9, e))) * (1 - .40 * smooth(210, 40, x))    # begins softly at the nose
    f = fbm(np.stack([x * .012, y * .05, 0 * x], -1), 3, 4)
    col = np.clip(rgb(b["col"]) * (1 + .18 * f[..., None] + .12 * noise(np.stack([x * .02 + y * .12, y * .1 - x * .05, 0 * x], -1), 8)[..., None]), 0, 1)
    W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1
    return Part("brows", V, F, [U[q] for q in F], W, follow(h, i, w), dict(color=col, alpha=a, rough=b.get("rough", .75), double=True))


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
    a = mh.asset("teeth", "teeth_base"); v = mh.fit(a, h.v); tg = mh.asset("tongue", "tongue01"); tv = mh.fit(tg, h.v) - [0, D.get("tongue_low", 0), D.get("tongue_low", 0)]
    if D.get("tongue_soft"):    # a round tongue without the groove
        E = np.concatenate([np.stack([f, np.roll(f, 1)], 1) for f in map(np.asarray, tg["f"])]); E = np.concatenate([E, E[:, ::-1]]); cnt = np.bincount(E[:, 0], minlength=len(tv))[:, None]
        for _ in range(D["tongue_soft"]): s = np.zeros_like(tv); np.add.at(s, E[:, 0], tv[E[:, 1]]); tv = tv * .5 + .5 * s / np.maximum(cnt, 1)
    tv = tv * [D.get("tongue_wide", 1), 1, 1]
    if D.get("tongue_round"): z = (tv[:, 2] - tv[:, 2].min()) / np.ptp(tv[:, 2]); tv = tv * np.stack([1 - D["tongue_round"] * smooth(.45, 1, z) ** 2, 0 * z + 1, 0 * z + 1], 1)    # a round front
    op = mh.fit(a, h.v + h.md["jaw_open"]) - v
    low = np.linalg.norm(op, axis=1) > .35 * np.linalg.norm(op, axis=1).max()
    V, F, U, B, n = [], [], [], [], 0
    m = D.get("teeth_n", 27)
    for lower in (0, 1):
        q = v[low if lower else ~low]; src = np.where(low if lower else ~low)[0]
        c = np.array([0, 0, q[:, 2].min() + .1 * np.ptp(q[:, 2])]); az = np.linspace(-1, 1, m) * (D.get("arch_low") if lower and D.get("arch_low") else D.get("arch", 70))
        A = np.degrees(np.arctan2(q[:, 0], q[:, 2] - c[2])); rad = np.hypot(q[:, 0], q[:, 2] - c[2])
        r = np.array([np.percentile(rad[np.abs(A - x) < 14], 88) for x in az]); r = nd.gaussian_filter1d(r, 1.6, mode="nearest"); r = (r + r[::-1]) / 2
        r = r * (1 if lower else D.get("teeth_wide", 1)) ** np.sin(np.radians(np.abs(az)))
        front = np.abs(A) < 40; y0, y1 = np.percentile(q[front, 1], [3, 97]); s = 1 if not lower else -1
        r = r * (1 - .12 * (np.abs(az) / 88) ** 2)
        r = r * (1 - (1 - D.get("teeth_slim", 1)) * np.sin(np.radians(np.abs(az))) ** 2)
        if lower: y0, y1 = y0 - .008, y1 - .008
        else: y0, y1 = y0 - .003, y1 - .002
        gum, edge = (y1, y0) if not lower else (y0, y1)
        H = edge - gum
        prof = [(0, .80), (.25, .95), (.42, 1.0), (.7, 1.0), (.94, .985), (1.0, .955), (.97, .90), (.5, .84)]
        if D.get("teeth_fine"): prof = [(0, .80), (.25, .95), (.42, 1.0), (.7, 1.0), (.965, .992), (1.0, .982), (.97, .962), (.5, .84)]    # thin at the edge: no dark line there
        for y, k in prof:
            V.append(np.stack([np.sin(np.radians(az)) * r * k, np.full(m, gum + H * y * 1.0) + (.0012 * s + D.get("teeth_arc", 0) * (.3 if lower else 1)) * (np.abs(az) / 88) ** 2 + (0 if lower else D.get("teeth_rise", 0) * y) * (np.abs(az) / 88) ** 2 + D.get("scallop", 0) * s * smooth(.8, 1, y) * np.exp(-(np.abs(az[:, None] - EDGES).min(1) / 1.6) ** 2) + (0 if lower else D.get("lateral", 0)) * smooth(.8, 1, y) * np.exp(-((np.abs(az) - 15.4) / 3.6) ** 4), c[2] - D.get("teeth_back", 0) + np.cos(np.radians(az)) * r * k], 1))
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
    c = mix(np.broadcast_to(rgb(D.get("tooth", "fbf6ec")), (512, 1024, 3)), rgb(D.get("teeth_grey", "d9cbb8")), D.get("teeth_line", .75) * smooth(1.1, .1, d) + .25 * smooth(30, 80, np.abs(az)))
    c = mix(c, rgb("d8848a"), smooth(gl + .02, gl - .02, v0)); c = mix(c, rgb("8a3b42"), smooth(.16, .0, v0) + smooth(*D.get("teeth_edge", (.74, .8)), v0))
    if D.get("teeth_tip"): c = mix(c, rgb(D["teeth_tip"][0]), D["teeth_tip"][1] * smooth(.675, .72, v0))    # the lower edge takes the rose of the mouth, not the green of the lawn
    if D.get("teeth_lip"): c = c * (1 - D["teeth_lip"] * smooth(.62, .22, v0) * (v0 < .74))[..., None]    # the lip's shadow
    if D.get("teeth_warm"): k = np.clip(smooth(D.get("teeth_dark", 26) - 6, D.get("teeth_dark", 26) + 20, np.abs(az)) + D.get("warm_tip", .8) * smooth(.55, .72, v0) + .5 * smooth(.42, .22, v0), 0, 1)[..., None]; c = c * (1 - k + k * np.array(D["teeth_warm"]))    # the shade between the lips is rosy, not grey
    if D.get("teeth_shade"): c = c * (1 - D["teeth_shade"] * smooth(D.get("teeth_dark", 26), D.get("teeth_dark", 26) + 32, np.abs(az)))[..., None]
    t = rgb(D.get("tongue", "d9737a")) * (1 - D.get("tongue_line", .18) * smooth(.012, .0, np.abs(x - .75)) + (.02 if D.get("tongue_soft") else .06) * noise(np.stack([x * 160, y * 160, 0 * x], -1), 2))[..., None]
    if D.get("tongue_shade"):    # the tongue sinks into the dark at the back and at its sides
        fv = np.array([(v1, u1[0], u1[1]) for f, g in zip(tg["f"], tg["ft"]) for v1, u1 in zip(f, tg["vt"][g])]); z = tv[fv[:, 0].astype(int), 2]; z = (z - z.min()) / np.ptp(z)
        k = np.linalg.lstsq(np.c_[fv[:, 1:], np.ones(len(fv))], z, rcond=None)[0]; z = k[0] * (x - .51) / .48 + k[1] * ((1 - y) - .05) / .9 + k[2]
        c0, back, side, s0, s1 = tuple(D["tongue_shade"]) + (.07, .20)[len(D["tongue_shade"]) - 3:]; t = mix(t, rgb(c0), np.clip(back * smooth(.72, .30, z) + side * smooth(s0, s1, np.abs(x - .75)), 0, 1))
    c = np.where((x > .5)[..., None], t, c)
    base = Part("t", tv, tg["f"], [tg["vt"][f] * [.48, .9] + [.51, .05] for f in tg["ft"]], np.ones((len(tv), 1)), {m2: mh.fit(tg, h.v + dd) - mh.fit(tg, h.v) for m2, dd in h.md.items()}, {})
    tp = thin(base, .55)
    F += [[k + n for k in f] for f in tp.F]; V = np.concatenate([V, tp.v]); U = np.array(U)
    mo = {}; c0 = np.array([0, v[~low, 1].mean(), v[:, 2].min()])
    for m2, dd in h.md.items():
        e = mh.fit(a, h.v + dd) - v
        t = (e[i] * w[..., None]).sum(1)
        if D.get("firm_teeth"):    # each arch moves as one piece
            k = len(t) // 2; t = np.repeat([np.array([0, 1.0, 0]) * D.get("teeth_up", {}).get(m2, 0) - np.array([0, 0, 1.0]) * D.get("teeth_rest", {}).get(m2, 0), t[k:].mean(0) * [0, 1, 1] - np.array([0, 1.0, .4]) * D.get("teeth_low", {}).get(m2, 0) - np.array([0, 0, 1.0]) * D.get("teeth_in", {}).get(m2, 0)], k, 0)
        mo[m2] = np.concatenate([t, tp.morphs[m2]])
        if m2 in ("laugh", "surprise", "jaw_open"): mo[m2] = inside(h, h.v + dd, V + mo[m2], c0) - V
    # the game adds these up; the lower teeth stay behind the chin in one piece, then too
    t = slice(len(V) - len(tp.v) - len(prof) * m, len(V) - len(tp.v))
    mixed = MIXED + ((("smirk", 1),) if "smirk" in D.get("lips", {}) else ())
    if max(np.sort(out_of_chin(h, V[t] + mo[o][t] * u + mo["jaw_open"][t], o, u))[-4] for o, u in mixed) > (.0004 if D.get("lips") else .0035):
        left = D.get("teeth_room", .012)    # no further than behind the lip
        for o, u in mixed:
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
