# SPDX-License-Identifier: Apache-2.0
"""Odalys, Pim and their friends: who they are and how they are built."""
import numpy as np
from scipy import ndimage as nd
import body, geo, hair, marks, mh, skin
from cast import add_buttons, cloth_folds, deep_neck, glasses, golf_shoe, hair_pad, hem_weights, leg_panels, paint_trousers, polo_paint, rod, trousers, tuck
from garment import *
from outfit import *
from paint import *
from skin import Part

LOW = [(0, 37), (18, 38), (36, 36), (48, 28), (60, 16), (70, -2), (79, -14), (85, -2), (92, 8), (106, 6), (118, -9), (135, -30), (180, -40)]
ODALYS = dict(
    macro=dict(gender=0, age=.74, muscle=.80, weight=.86, height=.33, proportions=.25, cup=.55, firm=.45, race={"african": 1.0}),
    detail={"head-round": .45, "head-fat-incr": .30, "head-age-incr": .15, "eye-scale-incr": .75, "eye-height2-decr": .1, "eye-corner2-down": .15, "eye-bag-incr": .15,
            "nose-scale-horiz-incr": .15, "nose-nostrils-width-incr": .2, "nose-volume-incr": .15, "nose-point-width-incr": .2, "nose-hump-incr": .1, "nose-scale-vert-decr": .2, "mouth-scale-horiz-incr": .35, "mouth-lowerlip-volume-incr": .35, "mouth-upperlip-volume-incr": .2, "neck-double-incr": .1,
            "mouth-angles-up": .4, "cheek-bones-incr": 1.0, "cheek-volume-incr": .30, "chin-width-decr": .15, "chin-prominent-incr": .2, "chin-height-decr": .15, "neck-scale-vert-decr": .25, "neck-scale-horiz-incr": .2,
            "lowerarm-muscle-incr": 1.0, "lowerarm-scale-horiz-incr": .35, "lowerarm-scale-depth-incr": .5, "lowerarm-fat-incr": .5, "upperarm-muscle-incr": .6, "measure-shoulder-dist-incr": .35, "stomach-pregnant-incr": .12, "measure-lowerleg-height-decr": .3},
    style=dict(head=1.17, eye=1.36, hand=1.16, foot=1.08, eye_open=-.03),
    mood={"mouthSmileLeft": .50, "mouthSmileRight": .50, "eyeSquintLeft": .2, "eyeSquintRight": .2, "browInnerUp": .25, "browOuterUpLeft": .15, "browOuterUpRight": .15},
    seed=31, scale=1.02,
    look=dict(tone="8f5c3c", light="b37a50", warm="6a3d26", blush="a84c36", blush_k=.45, nose_k=.2, lip="944a45", lip_k=.6, liner_k=.85, liner=.0020, shadow="6b4029", shadow_k=.3,
              src="old_african_female/old_darkskinned_female_diffuse.png", detail=.45, iris=.66, pupil=.44, eye=("1c0d06", "5a3212", "b07a34"),
              brow=dict(pts=[(.20, .25, .046), (.43, .35, .052), (.68, .34, .040), (.90, .21, .012)], col="a39d96", n=620, hair=8, lift=.003), rough=.58, lash=.75, lash_spikes=(8, 0), lash_base=.55, scalp="3a2c24", scalp_k=.85),
    hair=dict(col=("4d4947", "98938d", "dcd8d0"), curl=.35, contrast=.55, root=.12, tip=.40, sheen=.15, rough=.85, seed=14, round=.6, size=512),
)

ODALYS["look"]["extra"] = lambda *a: wrinkles(*a, k=.30)

PIM = dict(
    macro=dict(gender=1, age=.475, muscle=.18, weight=.04, height=.95, proportions=.45, race={"caucasian": 1.0}),
    detail={"head-oval": .5, "head-scale-vert-incr": .25, "head-scale-horiz-decr": .25, "eye-scale-incr": .8, "eye-height2-incr": .25, "eye-corner2-down": .25, "eye-corner1-up": .1, "nose-scale-vert-incr": .35,
            "nose-scale-horiz-decr": .2, "nose-point-up": .25, "nose-scale-depth-incr": .45, "nose-point-width-incr": .2, "mouth-scale-horiz-incr": .1, "mouth-angles-up": .4, "mouth-upperlip-volume-decr": .2, "cheek-volume-decr": .45,
            "cheek-bones-incr": .2, "chin-width-decr": .45, "chin-height-incr": .1, "chin-prominent-decr": .25, "ear-scale-incr": .9, "ear-wing-incr": .9, "ear-flap-incr": .3, "neck-scale-vert-incr": .9, "neck-scale-horiz-decr": .35,
            "measure-lowerarm-length-incr": .5, "measure-lowerleg-height-incr": .5, "measure-upperleg-height-incr": .3, "measure-shoulder-dist-decr": .5},
    style=dict(head=1.12, eye=1.36, hand=1.14, foot=1.16, eye_open=.02),
    mood={"mouthSmileLeft": .48, "mouthSmileRight": .48, "browInnerUp": .55, "browOuterUpLeft": .25, "browOuterUpRight": .25, "eyeWideLeft": .1, "eyeWideRight": .1, "mouthRollLower": .2},
    seed=22, scale=.815,
    look=dict(tone="e9b795", light="f3c8a8", warm="c97f5e", blush="d8674f", blush_k=.55, nose_k=.55, lip="c0756a", lip_k=.55, liner_k=.45, liner=.0013, shadow="b57f68", shadow_k=.35,
              src="young_caucasian_male/young_lightskinned_male_diffuse.png", detail=.03, iris=.60, pupil=.42, eye=("24331f", "6d8f5a", "c3d69c"), freckles=.35,
              brow=dict(pts=[(.17, .47, .038), (.42, .58, .046), (.66, .57, .038), (.88, .44, .012)], col="8a5a30", n=420, hair=6, lift=.002), lash=.45, lash_spikes=(7, 0), lash_base=.5, hairline=LOW, scalp="8a6238", scalp_k=.7),
    hair=dict(col=("5e3d1f", "9c6c38", "d6a566"), root=.25, tip=.3, sheen=.3, rough=.6, seed=41, size=512),
)


def wrinkles(h, D, c, P, N, q, k=.5):
    """Lines drawn by years of weather: beside and under the eyes."""
    X, Y, Z = np.abs(q[..., 0]), q[..., 1], q[..., 2]; f = 0 * X; line = lambda d, w: smooth(w, 0, np.abs(d))
    for a, b in ((.10, .30), (.0, .05), (-.10, -.22), (-.2, -.45)): t = (X - .84) / .26; f = np.maximum(f, line(Y - a - b * t * .8 - .05 * t * t, .030) * smooth(0, .25, t) * smooth(1, .5, t))
    for y0 in (-.24,): f = np.maximum(f, .5 * line(Y - y0 + .10 * np.cos((X - .5) * 4.5), .030) * smooth(.24, .34, X) * smooth(.80, .68, X))
    return mix(c, c * [.50, .42, .38], k * f * smooth(-.9, -.4, Z))


# ---- shared pieces

class Bits:
    """Many small solid pieces in one part."""

    def __init__(s, h): s.h, s.V, s.F, s.W, s.n = h, [], [], [], 0

    def add(s, v, f, w):
        v = np.asarray(v, float); s.V.append(v); s.F += [[int(i) + s.n for i in q] for q in f]; s.W.append(np.broadcast_to(w, (len(v), w.shape[-1]))); s.n += len(v); return s

    def part(s, name, col, rough=.3, metal=.9):
        k = len(s.h.names); return Part(name, np.concatenate(s.V), s.F, [np.zeros((len(q), 2)) + .5 for q in s.F], np.concatenate([np.pad(w, ((0, 0), (0, k - w.shape[1]))) for w in s.W]), {}, dict(color=np.ones((8, 8, 3)) * rgb(col), rough=rough, metal=metal))


def add_bone(h, name, head, tail, parent):
    h.bones[name] = dict(head=np.array(head, float), tail=np.array(tail, float), parent=parent); h.names.append(name); h.W = np.concatenate([h.W, np.zeros((len(h.W), 1))], 1)


def layer(D, fld, hem, ease, waist=0.0, slack=-.03, sleeve=0.0, sleeve_r=.06, cuff_r=None, frames=30, over=None, bend=.2, stiff=3, pins=(.012, .08)):
    """A draped top cut along any field fld(v, aw). Returns the sheet, its rest shape and the draped points."""
    h = D.h; s = D.t.cut(fld(D.t.v, D.aw)).main(); s.v = geo.even_edges(s.v, s.F); aw = parts_of(h, s)[0]; hold = np.unique(np.concatenate(geo.boundary(s.F)))
    v = geo.fair(s.v, s.F, 30, hold); y = v[:, 1]; sh = h.J["l-shoulder"][1]
    v = v + vnormals(v, s.F) * (ease + (1 - aw) * waist * smooth(sh, D.hip + .05, y))[:, None]
    if sleeve:
        ta, _ = h.arm(v); v = tube(v, arm_axis(h, v), np.interp(ta, [0, .08, sleeve], [0, sleeve_r, cuff_r or sleeve_r]), smooth(.35, .8, aw))
    v = geo.relax(v, s.F, 2, hold=hold); rest = v.copy()
    L = v[neck_loop(v, s.F, h)]; nk = np.linalg.norm(v[:, None] - L[None, ::3], axis=2).min(1)
    d = drape(v, s.F, h.v[:13380], h.bodyF, np.where(nk < pins[0], 1.0, .25 * smooth(pins[1], pins[0], nk)), frames, stiff, bend, .3, gap=.004, shrink=slack, over=over)
    return s, rest, geo.relax(d, s.F, 1, .4)


def on_cloth(v, F, front=True):
    """Finds the outside of a garment at x, y. Returns point and normal."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(np.asarray(v).tolist(), [list(map(int, f)) for f in F]); z = 1 if front else -1

    def f(x, y):
        q = t.ray_cast((float(x), float(y), z), (0, 0, -z))
        if q[0] is None: q = t.find_nearest((float(x), float(y), z * .1))
        n = np.array(q[1]); return np.array(q[0]), n if n[2] * z > 0 else -n
    return f


def sleeve_cuffs(g, h, s, d, width, thick, id, n=30):
    """A folded band round each sleeve end."""
    for l in geo.boundary(s.F):
        if abs(d[l][:, 0].mean()) < .15: continue
        sd = "l" if d[l][:, 0].mean() > 0 else "r"; p = resample(d[l], n); c = p.mean(0); u = h.J[sd + "-hand"] - h.J[sd + "-elbow"]; u /= np.linalg.norm(u)
        q = p - c; q -= (q @ u)[:, None] * u; r = np.linalg.norm(q, axis=1, keepdims=True); p = c + q / r * nd.gaussian_filter1d(r[:, 0], 3, mode="wrap")[:, None] * 1.05 - u * width * .32
        b = band(h, p, nearest_w(p, d, s.M @ h.W), u, width, thick); g.add(b[0], b[1], b[2], np.c_[np.zeros(len(b[0])), np.repeat([-.5, -.5, -.3, .3, .5, .5], n), np.tile(np.arange(n) / n, 6)], uv=b[3], ft=b[4], id=id)


def round_lock(H, P, R, W, k=5, col=None):
    """A round rope of hair along P."""
    n = len(P); T = np.gradient(P, axis=0); T /= np.linalg.norm(T, axis=1, keepdims=True); up = np.where(np.abs(T[:, :1]) > .85, [[0, 1.0, 0]], [[1.0, 0, 0]])
    S = np.cross(T, up); S /= np.linalg.norm(S, axis=1, keepdims=True); M = np.cross(S, T); a = np.arange(k) * 2 * np.pi / k
    V = np.concatenate([P[i] + R[i] * (np.cos(a)[:, None] * S[i] + np.sin(a)[:, None] * M[i]) for i in range(n)]); F = geo.grid(n, k, True); f = F[0]
    c = H.rng.uniform(.02, H.CAP - .12); L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; v = .90 - .80 * L / max(L[-1], .3)
    uv = [np.array([(c + .10 * j / k, v[i]), (c + .10 * (j + 1) / k, v[i]), (c + .10 * (j + 1) / k, v[i + 1]), (c + .10 * j / k, v[i + 1])]) for i in range(n - 1) for j in range(k)]
    Q = V[np.array(F)]; O = Q.mean(1) - np.repeat((P[1:] + P[:-1]) / 2, k, 0)
    if (np.cross(Q[:, 2] - Q[:, 0], Q[:, 3] - Q[:, 1]) * O).sum() < 0: F = [q[::-1] for q in F]; uv = [q[::-1] for q in uv]
    H._add(V, F, uv, np.repeat(W, k, 0), np.repeat(P, k, 0))


def locs(h, look):
    """Long locs from the hairline to a tie at the nape, then down the back on four bones."""
    H = hair.Hair(h); sk = H.sk; r = H.rng; ln = hair.line(hair.HAIRLINE_F); tie = (180, -4); D = lambda a, e: hair.direction(np.float64(a), np.float64(e))
    H.cap(ln, tie, cols=72, rows=9, lift=.004, ridge=.001, k=21, stop=.97)
    T = sk.at(D(*tie)[None], .020)[0]; b = h.bvh(); y0 = T[1]; L = look.get("long", .47); low = y0 - L

    def back(x, y):
        q = b.ray_cast((float(x), float(y), -1.0), (0, 0, 1))[0]; return -.05 if q is None else q[2]
    ys = np.linspace(0, 1, 15); zs = nd.gaussian_filter1d(np.minimum.accumulate([min(back(0, y0 - L * t), T[2] + .02) for t in ys]), 1.2, mode="nearest")
    mid = np.stack([0 * ys, y0 - L * ys, np.minimum(zs - .040, T[2] + .004 - .010 * smooth(0, .2, ys))], 1); bones = hair.chain(h, mid, 4)
    for lay, (cnt, lift, sc) in enumerate(((30, .006, 0), (23, .011, 14))):
        for i in range(cnt):
            az = (i + .5) / cnt * 296 - 148 + r.uniform(-2, 2); A = D(az, float(ln(az)) + 2.5 + sc); E = D(180 - .10 * az, tie[1] + r.uniform(-7, 9)); m = 8; t = np.linspace(0, 1, m)
            P = np.array([sk.at(hair.slerp(A, E, x)[None], lift + .004 * np.sin(np.pi * x) - .008 * (x < .02))[0] for x in t]); g = r.uniform(.0062, .0078)
            round_lock(H, P, g * (.30 + .70 * smooth(0, .30, t)) * (1 + .10 * np.sin(np.arange(m) * 2.4 + i)), H.head(m), 5)
    for sg, az, ln_, g in ((1, 80, .108, .0056), (1, 90, .086, .0050), (-1, 82, .098, .0056)):    # a few that got away
        m = 8; t = np.linspace(0, 1, m); A = sk.at(D(sg * az, float(ln(sg * az)) + 13)[None], .005)[0]; P = A + np.stack([sg * (.008 * np.sin(np.pi * t * .7) - .008 * t), -ln_ * t, .011 * np.sin(t * 5.2 + az) * smooth(0, .35, t)], 1)
        round_lock(H, P, g * smooth(-.25, .12, t) * (1 - .55 * smooth(.85, 1.0, t)) * (1 + .10 * np.sin(np.arange(m) * 2.4 + az)), H.head(m), 6)
    cnt = 26
    for i in range(cnt):
        ring = i % 3; x1 = ((i + .5) / cnt * 2 - 1) * .088 + r.uniform(-.008, .008); LL = L * r.uniform(.80, 1.06); m = 12; t = np.linspace(0, 1, m); y = y0 + .004 - LL * t
        f = np.clip((y0 - y) / L, 0, 1); y[0] += .006; x = x1 * (.22 + .78 * smooth(.0, .42, t)) + .006 * np.sin(t * 9 + i * 1.7); z = np.interp(f, ys, mid[:, 2]) + .016 - ring * .011 + .004 * np.sin(t * 7 + i)
        P = np.stack([x, y, z], 1); P[0] = T + [x1 * .12, -.004 + .004 * ring, .016]; P[1] = (P[0] + P[1]) / 2 + [0, .012 - .005 * ring, -.016]; g = r.uniform(.0070, .0090); W = bones(f)
        round_lock(H, P, g * (1 - .55 * smooth(.9, 1.0, t)) * (1 + .11 * np.sin(np.arange(m) * 2.1 + i)), W, 4 if ring == 1 else 5)
    a = np.linspace(0, 2 * np.pi, 17)[:-1]; c = T + [0, -.022, -.012]
    H.band = rod(np.stack([c[0] + .031 * np.cos(a), c[1] + .003 * np.sin(2 * a), c[2] + .024 * np.sin(a)], 1), .0085, True, 7); H.band_w = bones(np.full(len(H.band[0]), .05))
    return H


def captain_cap(h, sk, y_front, y_back, off=.021):
    """Band, soft wide crown that rises at the front, and a stiff peak. Returns pieces (v, F, id) and the height of the band's foot by angle."""
    n = 72; a = np.arange(n) * 360 / n - 180; c = np.cos(np.radians(a)); foot = lambda az: y_back + (y_front - y_back) * (.5 + .5 * np.cos(np.radians(az)))
    base = foot(a); R0 = head_ring(sk, a, base, off); ctr = np.array([0, 0, sk.C[2]]); o = (R0 - ctr) * [1, 0, 1]; r0 = np.linalg.norm(o, axis=1, keepdims=True); o = o / r0
    r0 = nd.gaussian_filter1d(r0[:, 0], 3, mode="wrap")[:, None]; rise = .5 + .5 * c; top = sk.top + .036; out = []
    ring = lambda q, dy: np.stack([ctr[0] + o[:, 0] * q, dy, ctr[2] + o[:, 2] * q], 1)
    B = [ring(r0[:, 0] - .005, base + .004), ring(r0[:, 0], base), ring(r0[:, 0] + .003, base + .004), ring(r0[:, 0] + .003, base + .040), ring(r0[:, 0] + .001, base + .044)]
    C = [B[-1]] + [ring(r0[:, 0] + w * (1 + .25 * rise), base + .044 + (np.maximum(top + .020 * rise - .004 * np.sin(a / 57.3 * 6), base + .07) - base - .044) * u) for w, u in ((.012, .12), (.030, .45), (.037, .72), (.033, .92), (.018, 1.02))]
    hi = top + .020 * rise; C += [ring((r0[:, 0] + .018 * (1 + .25 * rise)) * q, hi * 1 + d) for q, d in ((.78, -.002), (.45, -.006), (.05, -.007))]
    for rows, i in ((B, 0), (C, 1)):
        V = np.concatenate(rows); F = geo.grid(len(rows), n, True); f = F[2 * n + 5]; nr = np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]); out.append((V, F if nr @ ((V[f[0]] - ctr) * [1, 0, 1] - [0, .02 * i, 0]) > 0 else [q[::-1] for q in F], i))
    w = 60; m = 23; b = np.linspace(-w, w, m); e = np.sqrt(np.clip(1 - (b / w) ** 2, 0, 1)) ** .62; yb = foot(b); d = np.stack([np.sin(np.radians(b)) * .45, 0 * b, np.ones(m)], 1); d /= np.linalg.norm(d, axis=1, keepdims=True); edge = []
    for un in (0, 1):
        P = []
        for t in np.linspace(0, 1, 6):
            p = head_ring(sk, b, yb, off + .001) + d * (.050 * e * t)[:, None]; p[:, 1] += .007 - .018 * t * e - .006 * (b / w) ** 2 * t - .0035 * un; P.append(p)
        P = np.concatenate(P); g = geo.grid(6, m); nr = np.cross(P[g[m][1]] - P[g[m][0]], P[g[m][2]] - P[g[m][0]])[1]; out.append((P, [q[::-1] for q in g] if (nr > 0) == bool(un) else g, 2 + un)); edge.append(P[-m:])
    E = np.concatenate(edge); out.append((E, flip_out(E, geo.grid(2, m), np.array([0, y_front, sk.C[2]])), 2))
    return out, foot, lambda az, up, more: np.stack([np.sin(np.radians(az)) * (np.interp(az, a, r0[:, 0]) + more), foot(az) + up, ctr[2] + np.cos(np.radians(az)) * (np.interp(az, a, r0[:, 0]) + more)], 1)


# ---- the ferry captain

ODALYS_LOOKS = {
    "bridge": dict(vest="1d2b4d", lapel="16213c", shirt="f7f5ef", trim="f7f5ef", stripes=False, pants="ece5d4", side="1d2b4d", shoe=("1d2b4d", "f3efe4", "c9a24a"), band="141c33", crown="f8f6f0", cord="c0392f"),
    # for days with weather in them
    "squall": dict(vest="efb21e", lapel="d99a12", shirt="f7f5ef", trim="1d2b4d", stripes=True, pants="2a3a60", side="efb21e", shoe=("e8e2d2", "efb21e", "2a3a60"), band="8a2f28", crown="24345c", cord="efb21e"),
}


def odalys_v2(kind="bridge"):
    o = ODALYS_LOOKS[kind]; h = body.Human(ODALYS); h.bvh(); h.skull = sk = hair.Skull(h); H = locs(h, ODALYS["hair"]); J = h.J
    add_bone(h, "hat", [0, sk.C[1] + .06, sk.C[2]], [0, sk.C[1] + .14, sk.C[2]], "head"); D = Dress(h); col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}; gold = Bits(h)
    La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .01; hem = J["l-ankle"][1] - .012
    s, d = trousers(D, yw + .02, hem, .010, .088, .104, slack=-.03); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest, .032), id=0)
    pt = paint_trousers(h, col["pants"], yw + .02, hem, 0)

    def paint_b(P, N, i, A):
        c, h1 = pt(P, N, i, A); L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); q = np.abs(P[..., 2] - L[..., 2] + .004); k = (np.abs(P[..., 0]) > np.abs(L[..., 0]))
        k2 = smooth(.0115, .0105, q) * k; return mix(c, col["side"], k2), h1 + .0006 * k2
    # shirt with the sleeves rolled over the elbow
    Ls = La * .54; s1, rs1, d1, f1 = shirt(D, (.070, .068), .016, .060, Ls, yw + .02, .007, .076, .066)
    sh = J["l-shoulder"][1]; hv = D.hip + .012
    fv = lambda v, aw: soft_min(deep_neck(h, v, .235, .074, .012, .008), armhole_field(h, v, aw, -.004), v[:, 1] - hv - .012 * smooth(.0, .12, np.abs(v[:, 0])))
    s2, rs2, d2 = layer(D, fv, hv, .015, waist=.012, slack=-.015, over=(d1, s1.F), bend=.8, frames=26)
    d2 = outside(d2 + vnormals(d2, s2.F) * .003, d, s.F, .008, hv + .12); g2 = Garment(h, "top")
    k2 = fv(rs1, parts_of(h, s1)[0]); kp = [k2[q].min() < .030 for q in s1.F]; a = Sheet(s1.F, s1.M, rs1).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp)
    r1, rr1 = seal(a, a.v, b.v, .010, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr1, panel=top_panels(h, r1, rr1), id=0)
    lo = neck_loop(d1, s1.F, h); collar(g2, d1[lo], (d1, s1.F), h, stand=.022, fall=.050, point=.026, gap=.040, splay=1.0, open_=.5, lift=.005)
    sleeve_cuffs(g2, h, s1, d1, .050, .0055, 4)
    r2, rr2 = seal(s2, rs2, d2, .010, .0045); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.15)
    lv = geo.boundary(s2.F); ve = [rs2[l] for l in lv]; ln = rs2[neck_loop(rs2, s2.F, h)]; yv = ln[:, 1].min(); wv = s2.M @ h.W; on = on_cloth(d2, s2.F); arms = [rs1[l] for l in geo.boundary(s1.F) if abs(rs1[l][:, 0].mean()) > .1]
    ov = .052
    for k in range(3):
        for x in (-.050, .050):
            p, n = on(x * (1 + .10 * (k == 0)), yv - .030 - k * .062); v, f = disc(p, n, .0085, .0042, 12); gold.add(v, f, nearest_w(v, d2, wv))

    def paint_t(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); fr = N[..., 2] > 0; c = np.broadcast_to(col["shirt"], P.shape).copy(); h1 = .00005 * np.sin((x + z) * 2600) * np.sin(y * 2600) + cloth_folds(P, 1.0)
        pl = np.where(fr & (ax < .03), np.abs(ax - .0135), 1); c = c * (1 - .13 * smooth(.0012, .0004, pl))[..., None]; bt = np.where(fr, np.hypot(x, (y + .008) % .058 - .029), 1); c = mix(c, col["shirt"] * .80, smooth(.0052, .0044, bt)); h1 = h1 + .0012 * smooth(.0052, .0040, bt)
        if o["stripes"]:
            q = np.where(A["arm"] > .07, A["arm"], sh - y); c = mix(c, col["trim"], smooth(.0008, -.0008, np.abs((q % .026) - .013) - .0055))
        for q in (np.abs(np.where(ax > .12, A["arm"], 1) - .012),): c = c * (1 - .16 * smooth(.0014, .0004, q))[..., None]; h1 = h1 - .0009 * smooth(.0015, .0004, q)
        # the waistcoat
        w = np.broadcast_to(col["vest"], P.shape) * (1 + .07 * noise(P * 700, 3) + .05 * fbm(P * 12, 3, 5))[..., None]; en = edge_dist(P, [ln]); ed = edge_dist(P, ve); lp = smooth(.0305, .0295, en) * fr * (y > yv - .035)
        w = mix(w, col["lapel"], lp); hv1 = cloth_folds(P, .55) + .00010 * np.sin((x + z + y) * 1800) + .0014 * lp
        cut = np.where(fr, np.abs(x + ov + .012 - .10 * np.maximum(y - yv, 0)), 1) + (y > yv + .01); w = w * (1 - .35 * smooth(.0018, .0005, cut))[..., None]; hv1 = hv1 + np.where(fr & (x > -ov - .012), .0012, 0) * (y < yv + .01)
        for q in (np.abs(ed - .006), np.abs(cut - .005) + 0): hv1 = hv1 - .0005 * smooth(.0010, .0004, q) * (np.sin((x + y + z) * 1500) > -.4)
        pk = np.where(fr, np.maximum(np.abs(y - hv - .075 - .12 * (ax - .1)) - .008, np.abs(ax - .105) - .036), 1); w = w * (1 - .3 * smooth(.0016, .0005, np.abs(pk)))[..., None]; hv1 = hv1 + .0010 * smooth(.0008, -.0008, pk)
        if o["stripes"]: w = mix(w, np.clip(w * 1.35, 0, 1), .25 * smooth(.2, .7, fbm(P * 16, 3, 9)))
        c = np.where((i == 1)[..., None], w, c); h1 = np.where(i == 1, hv1, h1)
        e2, d_ = P[..., 1] - 5, P[..., 0]; cc = mix(np.broadcast_to(col["trim"], P.shape), col["shirt"] * .8, .7 * smooth(.0014, .0006, np.abs(np.minimum(e2, d_ + .002) - .006))); c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, 0, h1)
        zz = P[..., 1]; cu = np.broadcast_to(col["trim"], P.shape) * (1 - .16 * smooth(.05, .02, np.abs(zz + .18)) - .12 * smooth(.05, .02, np.abs(zz - .36)))[..., None]; c = np.where((i == 4)[..., None], cu, c); h1 = np.where(i == 4, .0014 * smooth(.02, -.02, np.abs(zz + .18) - .02), h1)
        return c, h1
    D.hide(f1(h.v, D.base_w(*ARM)), .018, arms=True)
    shoes = footwear(D, "low", sock=(-.005, .05), sole=.024, wide=.007, laces=4, size=512, paint=golf_shoe(*(rgb(q) for q in o["shoe"]), rgb("f3efe4"), sole=(.95, .93, .87)), rough=.65)
    # the cap can be taken off
    pc, foot, rim = captain_cap(h, sk, J["l-eye"][1] + .086, sk.C[1] + .024); hat = Garment(h, "hat"); peak = Garment(h, "peak"); C0 = sk.C
    for V, F, i in pc: (hat if i < 2 else peak).add(V, F, rigid(h, len(V), "hat"), panel=None if i != 1 else (V[np.array([f[0] for f in F])][:, 1] > sk.top + .022) * 1, id=i)

    def paint_cap(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; an = np.degrees(np.arctan2(x, z - C0[2])); u = y - foot(an); q = P * 1.0
        c = np.where((i == 0)[..., None], np.broadcast_to(col["band"], P.shape), col["crown"] * (1 + .04 * fbm(P * 20, 3, 2))[..., None]); s1 = np.sin(an * 2.2 + u * 300)
        leaf = (np.abs(an) < 58) & (i == 0) & (np.abs(u - .021) < .013 * (1 - .4 * (np.abs(an) / 58) ** 2)) & (np.abs(np.sin(np.abs(an) * .24 - np.abs(u - .021) * 90)) > .42) & (np.abs(an) > 11); c = np.where(leaf[..., None], rgb("e6ba55"), c)
        c = np.where(((i == 0) & (u > .0395))[..., None], rgb("e6ba55") if kind == "bridge" else col["cord"], c); h1 = np.where(i == 0, .00025 * np.sin(an * 14) + .0008 * leaf, .0035 * fbm(P * 26, 3, 4))
        return c, h1
    paint_peak = lambda P, N, i, A: (np.where((i == 3)[..., None], rgb("3a3f4d"), rgb("15171d")) * (1 + 0 * P), 0 * i)
    D.parts.append(peak.finish(64, paint_peak, None, rough=.2, normal=False))
    # gold cord over the peak, and a ship's wheel in front
    e = np.linspace(-62, 62, 34); p = rim(e, .009, .0055); v, f = rod(p, .0034, False, 6); gold.add(v, f, rigid(h, len(v), "hat"))
    for sg in (0, -1): v, f = disc(p[sg], (p[sg] - C0) * [1, 0, 1], .0065, .004, 10); gold.add(v, f, rigid(h, len(v), "hat"))
    p = rim(np.array([0.0]), .030, .0060)[0]; t = np.arange(16) * np.pi / 8
    v, f = rod(p + np.stack([.0125 * np.cos(t), .0125 * np.sin(t), 0 * t], 1), .0024, True, 5); gold.add(v, f, rigid(h, len(v), "hat"))
    for k in range(4): q = np.array([np.cos(k * np.pi / 4), np.sin(k * np.pi / 4), 0]); v, f = rod(p + np.linspace(-.0205, .0205, 3)[:, None] * q, .0017, False, 5); gold.add(v, f, rigid(h, len(v), "hat"))
    # reading glasses on a cord
    cord, wire = Bits(h), Bits(h); neck = J["neck"]; yg = sh - .135; w1 = s1.M @ h.W; cl = np.concatenate([d1, d2]); cw = np.concatenate([w1, wv]); both = on_cloth(cl, list(s1.F) + [[int(i) + len(d1) for i in f] for f in s2.F])
    for g_ in (1, -1):
        c0, n0 = both(g_ * .026, yg); t = np.arange(20) * np.pi / 10; pr = np.array([both(g_ * .026 + .0235 * np.cos(q), yg + .0175 * np.sin(q))[0] for q in t]); pr[:, 2] = np.maximum(pr[:, 2], pr[:, 2].mean()) + .010
        v, f = rod(pr, .0026, True, 5); wire.add(v, f, nearest_w(v, cl, cw)); P = []
        side = np.array([both(g_ * (.050 + .034 * q), yg + .010 + (neck[1] + .012 - yg - .010) * q)[0] + [0, .002, .009] for q in np.linspace(0, .93, 9)]); az = np.radians(np.linspace(68, 180, 7)); bk = np.stack([g_ * np.sin(az) * .083, np.full(7, neck[1] + .030), neck[2] + np.cos(az) * .078], 1)
        P = nd.gaussian_filter1d(np.concatenate([side, bk]), .8, axis=0, mode="nearest"); v, f = rod(P, .0017, False, 5); cord.add(v, f, nearest_w(v, cl, cw))
    b0 = np.array([both(x, yg + .004)[0] for x in (-.004, 0, .004)]); b0[:, 2] = pr[:, 2].max(); v, f = rod(b0, .0017, False, 5); wire.add(v, f, nearest_w(v, cl, cw))
    v, f = H.band; cord.add(v, f, H.band_w)
    e = h.v[[i for i in mh.target(mh._names()["l-ear-scale-incr"])[0] if i < 13380]]; e = e[e[:, 1] < np.percentile(e[:, 1], 6)]; e = e[np.argmax(e[:, 0])]; t = np.arange(16) * np.pi / 8
    for g_ in (1, -1): v, f = rod(np.stack([np.full(16, g_ * (e[0] + .001)), e[1] - .012 + .015 * np.cos(t), e[2] + .015 * np.sin(t)], 1), .0020, True, 5); gold.add(v, f, rigid(h, len(v)))
    D.parts += [gold.part("gold", "eebf58"), wire.part("wire", "2c1a12", .25, 0), cord.part("cord", o["cord"], .8, 0)]
    D.thin = dict(shoes=.55, top=.52, bottom=.55, hat=.8); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 1024), bottom=(g, paint_b, 1024), shoes=shoes, hat=(hat, paint_cap, 512))


def odalys_v2_b(): return odalys_v2("squall")


# ---- the clock repairer's apprentice

def parted(h, look):
    """Fine hair combed flat from a side parting, and one tuft at the crown that will not lie down."""
    H = hair.Hair(h); sk = H.sk; r = H.rng; ln = hair.line(LOW); D = lambda a, e: hair.direction(np.float64(a), np.float64(e)); crown = (168, 62)
    H.cap(ln, crown, cols=72, rows=9, lift=.007, ridge=.0015, k=17)
    fall = lambda sx, dn, bk: (lambda d, t: np.array([sx * (1 - .4 * t), -dn * (.25 + t), bk]))
    slim = lambda t: smooth(-.6, .2, t) * (1 - .85 * smooth(.55, 1.03, t))
    for el0, cnt, L, w, lf in ((14, 24, .055, .026, .007), (34, 22, .070, .028, .011)):    # sides and back
        for i in range(cnt):
            az = 62 + 236 * (i + .5) / cnt + r.uniform(-3, 3); a = (az + 180) % 360 - 180; b = smooth(110, 150, abs(a)); e = float(ln(a)) + el0 * (1 + .55 * b)
            H.scalp_lock(a, e, L * r.uniform(.9, 1.15) * (1 + .35 * b), w, fall(0, 1, -.35), n=6, seg=3, lift=(lf * .7, lf, lf * .6), thick=.16, prof=slim)
    for i in range(15):    # over the top, away from the parting
        s = (i + .5) / 15; az = 27 + 118 * s; el = 42 + 23 * np.sin(np.pi * min(.08 + s * 1.1, 1)) + r.uniform(-1, 1)
        H.scalp_lock(az, el, .165 * (1 - .22 * s) * r.uniform(.93, 1.07), .036, lambda d, t, s=s: np.array([-1.0, .22 - .95 * t - .1 * (s < .2), .16 - .55 * s]), n=10, seg=3, lift=(.006, .020, .019, .009), thick=.18, prof=slim, roll=r.uniform(-.1, .1))
        if i < 12: H.scalp_lock(az + 3, el - 2, .085 * r.uniform(.9, 1.1), .030, lambda d, t, s=s: np.array([1.0, -.6 - .5 * t, -.25 - .4 * s]), n=7, seg=3, lift=(.005, .013, .008), thick=.16, prof=slim)
    for i in range(9):    # the fringe, brushed off the forehead
        az = 26 - 72 * (i + .5) / 9; H.scalp_lock(az, 38.5 - .06 * abs(az - 10) + r.uniform(-.6, .6), .105 * r.uniform(.9, 1.1), .034, lambda d, t: np.array([-1.0, .75 - 1.1 * t, -.35]), n=8, seg=3, lift=(.004, .013, .015, .008), thick=.18, prof=slim)
    for i, (a, up, sx) in enumerate(((0, .060, .10), (10, .048, .45), (-12, .052, -.35), (4, .036, .8), (-4, .040, -.75))):    # the tuft
        p0 = sk.at(D(crown[0] + a, crown[1] + 8)[None], .008)[0]; t = np.linspace(0, 1, 8)[:, None]; P = p0 + np.array([sx * .02, 1.0, -.25]) * up * t + np.array([sx * .044, -.020, .040]) * t ** 2
        H.lock(P, np.tile([0, .3, -1.0], (8, 1)), .019, .3, i % 4, seg=3, prof=lambda t: smooth(-.5, .25, t) * (1 - .92 * smooth(.3, 1.02, t)))
    return H


PIM_LOOKS = {
    "bench": dict(knit="7d2b45", rib="66203a", cog=None, patch="a5713c", tie="c8942f", shirt="f4efe2", pants="a3906c", check="6d5b40", short=False, sock="c8942f", shoe=("6b4226", "50301a", "2c1a10")),
    # his own pattern, his own knees
    "sunday": dict(knit="7fb0c4", rib="33566e", cog="f6efdc", patch="33566e", tie="b8452f", shirt="fbf8f0", pants="33456b", check="33456b", short=True, sock="f3ead2", shoe=("f1ebdc", "b8452f", "33456b")),
}


def pim_v3(kind="bench"):
    o = PIM_LOOKS[kind]; h = body.Human(PIM); h.bvh(); h.skull = hair.Skull(h); H = parted(h, PIM["hair"]); D = Dress(h); J = h.J; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}
    La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .02; sh = J["l-shoulder"][1]; knee, ank = J["l-knee"][1], J["l-ankle"][1]
    hem = knee + .055 if o["short"] else ank + .125
    s, d = trousers(D, yw + .02, hem, .008, .082 if o["short"] else .056, .054, slack=-.03, thigh_r=.100 if o["short"] else .0); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0)
    pt = paint_trousers(h, col["pants"], yw + .02, hem, 0, crease=not o["short"])

    def paint_b(P, N, i, A):
        c, h1 = pt(P, N, i, A); L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); an = np.arctan2(P[..., 0] - L[..., 0], P[..., 2] - L[..., 2]); u, v = np.minimum(np.abs((an / (np.pi / 5)) % 1 - .5), 1) * .045, np.abs((P[..., 1] % .045) - .0225)
        return mix(c, col["check"], .55 * (smooth(.0015, .0006, np.minimum(u, v)) + .4 * smooth(.0015, .0006, np.abs(np.minimum(u, v) - .0045))).clip(0, 1) * (not o["short"])), h1
    # shirt: collar, front and cuffs show. The cardigan sleeves stop too early
    s1, rs1, d1, f1 = shirt(D, (.052, .052), .012, .026, La - .098, yw + .02, .005, .040, .031, slack=-.02)
    hv = D.hip - .035; Lc = La - .128
    fv = lambda v, aw: soft_min(deep_neck(h, v, .185, .062, .014, .008), sleeve_field(h, v, aw, Lc), v[:, 1] - hv)
    s2, rs2, d2 = layer(D, fv, hv, .010, waist=.006, slack=-.02, sleeve=Lc, sleeve_r=.050, cuff_r=.040, over=(d1, s1.F), bend=.5, frames=28)
    d2 = outside(d2 + vnormals(d2, s2.F) * .002, d, s.F, .007, hv + .14); g2 = Garment(h, "top")
    k2 = fv(rs1, parts_of(h, s1)[0]); kp = [k2[q].min() < .028 for q in s1.F]; a = Sheet(s1.F, s1.M, rs1).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp); r1, rr1 = seal(a, a.v, b.v, .008, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr1, panel=top_panels(h, r1, rr1), id=0)
    lo = neck_loop(d1, s1.F, h); collar(g2, d1[lo], (d1, s1.F), h, stand=.016, fall=.040, point=.024, gap=.010, lift=.005)
    r2, rr2 = seal(s2, rs2, d2, .012, .0045); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.15)
    lv = geo.boundary(s2.F); ln = rs2[neck_loop(rs2, s2.F, h)]; yv = ln[:, 1].min(); wv = s2.M @ h.W; on = on_cloth(d2, s2.F); ends = [rs2[l] for l in lv if rs2[l][:, 1].mean() < yv - .05 or abs(rs2[l][:, 0].mean()) > .1]
    # knitted tie, tucked in
    on1 = on_cloth(d1, s1.F); yt = d1[lo][:, 1].min() - .002; T = [(.0, .009, .006), (.008, .014, .011), (.024, .010, .010), (.030, .012, .006), (.10, .018, .005), (yt - yv + .03, .020, .005)]; V = []
    for dy, w, up in T:
        for x in (-1, -.5, .5, 1): p, n = on1(0, yt - dy); V.append(np.array([x * w, yt - dy, p[2] + up * (1 if abs(x) < .8 else .55)]))
    V = np.array(V); F = flip_out(V, geo.grid(len(T), 4), V.mean(0) - [0, 0, .1]); g2.add(V, F, nearest_w(V, d1, s1.M @ h.W), id=4)
    brass, horn = Bits(h), Bits(h)
    by = [yv - .016 - k * (yv - .034 - hv) / 4 for k in range(5)]
    for y in by: p, n = on(.004, y); v, f = disc(p + n * .001, n, .0078, .0035, 11); horn.add(v, f, nearest_w(v, d2, wv))
    # the watch chain, from the second button to the pocket
    x = np.linspace(.004, .088, 15); y = np.interp(x, [.004, .088], [by[2], hv + .098]) - .034 * np.sin(np.pi * np.linspace(0, 1, 15)); P = np.array([on(a, b)[0] + on(a, b)[1] * .0045 for a, b in zip(x, y)]); v, f = rod(P, .0034, False, 5); brass.add(v, f, nearest_w(v, d2, wv))

    def paint_t(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); fr = N[..., 2] > 0; ta = A["arm"]; arm = (ta > .05) & (ax > J["l-shoulder"][0])
        c = np.broadcast_to(col["shirt"], P.shape) * (1 - .07 * (np.sin((x + z) * 900) > .6))[..., None]; h1 = cloth_folds(P, .8)
        q = np.abs(ta - La + .098 + .022); c = c * (1 - .2 * smooth(.0014, .0004, q))[..., None]
        w = np.broadcast_to(col["knit"], P.shape) * (1 + .05 * np.sign(np.sin(y * 480)) * np.sin((x + z) * 420) + .06 * fbm(P * 11, 3, 5))[..., None]; hk = .0007 * np.abs(np.sin((x + z) * 420 + .9 * np.sin(y * 480))) + cloth_folds(P, 1.0)
        L = np.where(arm, ta, sh - y); 
        if o["cog"]:
            # two rows of wheels that turn into each other, and a row of teeth
            for c0, k in ((.155, .036), (.060, .022)):
                an = np.arctan2(x, z - J["spine-3"][2]); u = np.where(arm, np.arctan2(y - arm_axis(h, P.reshape(-1, 3)).reshape(P.shape)[..., 1], z) * .05, an * .155); p = ((u / (2.3 * k)) % 1 - .5) * 2.3 * k; q = L - c0; r_ = np.hypot(p, q); th = np.arctan2(q, p); R = k * (.86 + .14 * np.sign(np.sin(th * 9)))
                w = mix(w, col["cog"], smooth(.0012, -.0012, r_ - R) * smooth(-.0012, .0012, r_ - k * .42) + smooth(.0012, -.0012, r_ - k * .16))
            for q0 in (.106, .205, .30): w = mix(w, col["rib"], smooth(.0012, -.0012, np.abs(L - q0) - .0045)); w = mix(w, col["tie"], smooth(.0012, -.0012, np.abs(L - q0 - .010) - .0020))
        en, ed = edge_dist(P, [ln]), edge_dist(P, ends); st = np.where(fr & (y < yv + .004), np.abs(x), 1) - .0135; rib = np.maximum(smooth(.0255, .0245, en), np.maximum(smooth(.046, .045, ed), smooth(.0006, -.0006, st)))
        w = mix(w, col["rib"], rib); rr = .0013 * np.sin(np.where(ed < .046, np.arctan2(x - np.sign(x) * arm * .3, z) * 150, (y + x) * 1300)); hk = hk * (1 - rib) + rib * (rr + .0010)
        cut = np.where(fr & (y < yv), np.abs(x + .0135), 1); w = w * (1 - .45 * smooth(.0018, .0005, cut))[..., None]
        # patches on the elbows, a pocket each side
        for sd in "lr":
            e = J[sd + "-elbow"]; q = P - e; el = np.linalg.norm(q * [1.0, 1.0, 1.0], axis=-1); k = smooth(.052, .0505, el) * (N[..., 2] < .25) * arm; w = mix(w, col["patch"] * (1 + .08 * noise(P * 500, 2))[..., None], k); hk = hk * (1 - k) + .0012 * k; w = w * (1 - .3 * smooth(.0012, .0004, np.abs(el - .047)) * k * (np.sin((x + y + z) * 1300) > -.2))[..., None]
        pk = np.where(fr & ~arm, np.maximum(np.abs(y - hv - .098) - .009, np.abs(ax - .088) - .036), 1); w = mix(w, col["rib"], smooth(.0008, -.0008, pk)); hk = hk + .0012 * smooth(.0008, -.0008, pk)
        c = np.where((i == 1)[..., None], w, c); h1 = np.where(i == 1, hk, h1)
        c = np.where((i == 2)[..., None], col["shirt"] * (1 - .14 * smooth(.0014, .0006, np.abs(np.minimum(P[..., 1] - 5, x + .002) - .006)))[..., None], c); h1 = np.where(i == 2, 0, h1)
        tk = np.sin((x + y) * 1700) * np.sin((x - y) * 1700); c = np.where((i == 4)[..., None], col["tie"] * (1 + .16 * tk)[..., None], c); h1 = np.where(i == 4, .0006 * tk, h1)
        return c, h1
    D.hide(f1(h.v, D.base_w(*ARM)), .016, arms=True)
    top = .27 if o["short"] else .140; base = golf_shoe(*(rgb(q) for q in o["shoe"]), col["sock"], sole=(.78, .62, .42) if not o["short"] else (.95, .93, .88), saddle=o["short"])

    shoes = footwear(D, "low", sock=(-.005, top), sole=.022, laces=5, size=512, paint=base, rough=.5)
    gl = glasses(h, r=.0325, wire=.0036); gl.mat = dict(color=np.ones((8, 8, 3)) * rgb("35221a"), rough=.22); rim = Bits(h)    # thick glass shows as a pale ring inside the frame
    m = gl.v[:, 0] > 0; ex = J["l-eye"][0] + .002; ey = J["l-eye"][1] - .002; z = np.percentile(gl.v[:, 2], 90); t = np.arange(28) * 2 * np.pi / 28
    for g_ in (1, -1): X = ex + .0290 * np.cos(t); v, f = rod(np.stack([g_ * X, ey + .0278 * np.sin(t), z - .0030 - .10 * np.maximum(X - .02, 0) ** 1.6], 1), .0019, True, 5); rim.add(v, f, rigid(h, len(v)))
    D.parts += [gl, rim.part("lens", "cfe3e6", .12, 0), brass.part("brass", "e2b04e", .3), horn.part("horn", "e9d8b4", .35, 0)]
    D.thin = dict(shoes=.6, top=.68, bottom=.55); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 1024), bottom=(g, paint_b, 1024), shoes=shoes)


def pim_v3_b(): return pim_v3("sunday")
