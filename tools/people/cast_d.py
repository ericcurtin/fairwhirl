# SPDX-License-Identifier: Apache-2.0
"""More golfers: a show wrestler and a stage magician."""
import numpy as np
from scipy import ndimage as nd
from scipy.interpolate import PchipInterpolator
import body, geo, hair, skin
from cast import ARM, cloth_folds, palm_normal, Dress, Garment, Part, Sheet, deep_neck, footwear, girdle, golf_shoe, hair_pad, hand_panels, nearest_w, neck_loop, palm_normal, rigid, rod, round_body, slim_skirt, top_panels, tights, trousers, tuck, work_boot
from garment import *
from outfit import *
from paint import *

__all__ = ["marisol_v2", "marisol_v2_b", "ignatius_v2", "ignatius_v2_b"]

# ---------------------------------------------------------------- shared


def star(x, y, r, turn=0.0, k=.46):
    """How far inside a five-pointed star a point is. Up is y."""
    b = np.pi / 5; m = np.abs((np.arctan2(x, y) + turn + b) % (2 * b) - b); px, py = r * k * np.cos(b), r * k * np.sin(b)
    return r * py / (np.sin(m) * (r - px) + np.cos(m) * py) - np.hypot(x, y)


def spangle(u, v, cell, size, seed=0, share=.8):
    """Stars strewn over a plane, none of them in rank and file."""
    i, j = np.floor(u / cell), np.floor(v / cell); best = np.full(u.shape, -1.0)
    rnd = lambda a, b, s: (lambda q: q - np.floor(q))(np.sin(a * 127.1 + b * 311.7 + s * 74.7 + seed) * 43758.5453)
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            p, q = i + a, j + b; cx, cy = (p + .5 + .5 * (rnd(p, q, 1) - .5)) * cell, (q + .5 + .5 * (rnd(p, q, 2) - .5)) * cell
            r = size * (.45 + .75 * rnd(p, q, 3) ** 2); best = np.maximum(best, np.where(rnd(p, q, 4) < share, star(u - cx, v - cy, r, rnd(p, q, 5) * 1.2), -1))
    return best


def slab(V, thick, m, wrap=False):
    """A sheet given as rows of m points becomes a plate: V outside, a second layer inside, edges closed."""
    n = len(V) // m; F = geo.grid(n, m, wrap); N = vnormals(V, F); c = V.mean(0)
    I = V - N * thick if ((V - c) * N).sum() > 0 else V + N * thick; flip = ((V - c) * N).sum() < 0; k = len(V)
    out = [f[::-1] if flip else f for f in F]; inn = [[i + k for i in f[::-1]] for f in out]
    e = {}
    for f in out:
        for a, b in zip(f, f[1:] + f[:1]): e[(a, b)] = 1
    side = [[b, a, a + k, b + k] for a, b in e if (b, a) not in e]
    return np.concatenate([V, I]), out + inn + side


def flap(h, y0, y1, a0, a1, flare=.05, ease=.012, n=48, rows=12, k=1.8, legs=True):
    """Cloth that hangs from the waist between two angles, which may change on the way down (t from 0 to 1).
    Returns points, faces, weights and (angle, t, share across)."""
    V, A = [], []; w = np.linspace(0, 1, n)
    for t in np.linspace(0, 1, rows):
        r, c = round_body(h, y0 + (y1 - y0) * t, 96, legs); a = a0(t) + (a1(t) - a0(t)) * w; q = nd.map_coordinates(r, [a / (2 * np.pi) * 96], order=1, mode="grid-wrap") + ease * (.6 + .4 * t) + flare * t ** k
        V.append(np.stack([np.sin(a) * q, np.full(n, y0 + (y1 - y0) * t), c[2] + np.cos(a) * q], 1)); A.append(np.stack([a, np.full(n, t), w], 1))
    V, A = np.concatenate(V), np.concatenate(A); F = flip_out(V, geo.grid(rows, n), np.array([0, (y0 + y1) / 2, c[2]])); W = np.zeros((len(V), len(h.names))); t = A[:, 1]; sh = .85 * smooth(.1, 1, t); l = smooth(-.07, .07, V[:, 0])
    for b, x in (("pelvis", 1 - sh), ("thigh_l", sh * l), ("thigh_r", sh * (1 - l))): W[:, h.names.index(b)] = x
    return V, F, W, A


def smooth_path(P, n):
    t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; f = PchipInterpolator(t / t[-1], P)
    return f(np.linspace(0, 1, n))


def plate(c, n, up, rx, ry, thick, seg=24):
    """A cast metal shield. Returns points, faces and flat picture coordinates from 0 to 1."""
    n = n / np.linalg.norm(n); s = np.cross(up, n); s /= np.linalg.norm(s); u = np.cross(n, s); t = np.arange(seg) * 2 * np.pi / seg
    V, U = [], []
    for k, z in ((1, 0), (1, .7), (.95, 1), (.86, 1), (.82, .72), (.5, .86), (.12, .95)):
        p = np.stack([np.cos(t) * k, np.sin(t) * k], 1); V.append(c + s * p[:, :1] * rx + u * p[:, 1:] * ry + n * thick * z - n * (p[:, :1] ** 2) * rx * .16); U.append(p * .48 + .5)
    V, U = np.concatenate(V), np.concatenate(U); F = geo.grid(7, seg, True) + [[6 * seg + i for i in range(seg)]]; f = F[2 * seg]
    return V, ([q[::-1] for q in F] if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ n < 0 else F), U


def press(h, ln, by=.007):
    """The scalp gives way under the hair, so it never shows through."""
    d = h.v - h.skull.C; h.v = h.v - d / np.linalg.norm(d, axis=1, keepdims=True) * (by * hair.scalp_zone(ln, 4)(h, h.v))[:, None] * (np.linalg.norm(d, axis=1) < .25)[:, None]
    old = h.morph; sunk = old({}); h.morph = lambda u: old(u) - sunk    # and stays there in every expression


def smooth_cheeks(h, by=26):
    """Takes the sharp fold beside the mouth out of the face and out of every expression."""
    e = (h.J["l-eye"] + h.J["r-eye"]) / 2; q = h.v[:13380] - e; q[:, 0] = np.abs(q[:, 0]); L = geo.lap(h.bodyF, 13380)
    k = (smooth(1, .45, np.linalg.norm((q - [.058, -.082, .015]) / [.026, .042, .05], axis=1)) * smooth(.038, .048, q[:, 0]))[:, None]
    def even(v):
        v = v.copy()
        for _ in range(by): v[:13380] += k * .5 * (L @ v[:13380] - v[:13380])
        return v
    v0 = h.v; old = h.morph; h.v = even(v0); del h._b; h.morph = lambda u: even(v0 + old(u)) - h.v


# Teeth with gaps, the lips never over them, cheeks that rise without a crease.
SMILE = dict(soft=26, firm_teeth=True, teeth_line=.6, teeth_slim=.84, gum=.17, arch=60, teeth_n=41, teeth_arc=.008, teeth_back=.002, scallop=.0007, teeth_lip=.45, teeth_shade=.7, teeth_dark=14, mouth_in=(.001, 24), lip_soft=2.6)


# ---------------------------------------------------------------- Marisol Quintanar, show wrestler

MARISOL = dict(
    macro=dict(gender=0, age=.54, muscle=.90, weight=.58, height=.42, proportions=.62, cup=.42, firm=.9, race={"caucasian": .55, "asian": .30, "african": .15}),
    detail={"head-oval": .75, "head-diamond": .15, "head-fat-decr": .35, "head-scale-horiz-decr": .15, "eye-scale-incr": .9, "eye-corner2-up": .45, "eye-height2-incr": .05, "nose-scale-horiz-decr": .30, "nose-point-width-decr": .35, "nose-volume-decr": .25, "nose-hump-incr": .08, "nose-point-up": .25, "nose-scale-vert-decr": .15,
            "mouth-scale-horiz-incr": .05, "mouth-upperlip-volume-incr": .45, "mouth-lowerlip-volume-incr": .50, "mouth-angles-up": .40, "mouth-cupidsbow-incr": .4, "cheek-bones-incr": .55, "cheek-volume-incr": .12, "chin-width-decr": .45, "chin-bones-decr": .25, "chin-cleft-incr": .12,
            "chin-prominent-incr": .15, "chin-jaw-drop-decr": .3, "eyebrows-angle-up": .12, "eyebrows-trans-up": .2, "neck-scale-horiz-decr": .10, "neck-scale-vert-incr": .15, "stomach-tone-incr": .9, "measure-waist-circ-decr": .3, "measure-upperarm-circ-incr": .3, "measure-thigh-circ-incr": .25, "measure-calf-circ-incr": .2},
    style=dict(head=1.20, eye=1.32, hand=1.12, foot=1.08, eye_open=.0),
    mood={"mouthSmileLeft": .40, "mouthSmileRight": .50, "browOuterUpRight": .30, "browOuterUpLeft": .15, "browInnerUp": .15, "eyeSquintLeft": .15, "eyeSquintRight": .15},
    seed=31,
    look=dict(tone="b9774c", light="cb8c5e", warm="944f2f", blush="c45a45", blush_k=.32, nose_k=.12, lip="b23f55", lip_k=.85, liner_k=.95, liner=.0026, shadow="7a2f6a", shadow_k=.55, size=1024, ao=.25,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.12, **SMILE, iris=.63, pupil=.42, eye=("1d0f08", "5d3517", "b27a3e"), scalp="1a1216", scalp_k=.92,
              brow=dict(pts=[(.19, .25, .046), (.42, .34, .056), (.68, .39, .042), (.92, .28, .010)], col="2a1a18", n=620)),
    hair=dict(col=("0b080c", "221a22", "4b3c48"), dye=("e0247d", "ff7fb4"), root=.2, tip=.0, sheen=.28, rough=.55, seed=14, contrast=.7, round=.6),
)

MARISOL_LOOKS = {
    # stars on violet, and the belt she won in Laguna Hall
    "main": dict(top="4a2796", side="e8357f", star="ffcb3d", trim="ffcb3d", short="17a8a6", short2="0f7f86", sash="e8357f", lining="ffcb3d", boot="4a2796", boot2="ffcb3d", sole="f4efe4", mask="e8357f", mask2="ffcb3d", mask3="20c4c0", tape="f3efe6", pad="17a8a6", leg="short"),
    # black and turquoise for a night on tour, long tights
    "comet": dict(top="1f1a2a", side="12aaa6", star="ff8a3c", trim="ff8a3c", short="1f1a2a", short2="12aaa6", sash="ff5f3c", lining="ffd27a", boot="12aaa6", boot2="ff8a3c", sole="f4efe4", mask="ff5f3c", mask2="ffd27a", mask3="12aaa6", tape="ffd27a", pad="ff5f3c", leg="long"),
}


def dyed(H, dye, a=.50, b=.80):
    """Colours the ends of the hair."""
    part = H.part

    def f(look, *x, **k):
        p = part(look, *x, **k); c = p.mat["color"]; n = c.shape[0]; y, x_ = np.mgrid[0:n, 0:n] / n
        l = c.mean(-1, keepdims=True); l = np.clip(l / np.percentile(l, 92), 0, 1); d = mix(np.broadcast_to(rgb(dye[0]), c.shape) * (.55 + .45 * l), np.broadcast_to(rgb(dye[1]), c.shape), (l[..., 0] ** 2) * .7)
        p.mat["color"] = mix(c, d, smooth(a, b, y + .05 * np.sin(x_ * 90)) * (x_ > H.CAP)); return p
    H.part = f
    return H


def crest(h, look):
    """Tight rows at the sides, a thick mane down the middle of the head and over the back of the neck."""
    H = hair.Hair(h); sk = H.sk; r = H.rng; k = h.st["head"] / 1.2; ln = hair.line(hair.HAIRLINE_F); D = lambda a: np.array([0, np.sin(np.radians(a)), np.cos(np.radians(a))])
    H.cap(ln, (180, 74), cols=112, rows=11, lift=.004, ridge=.0062, k=26, stop=.98)
    top, low = sk.C[1] + .055, h.J["neck"][1] - .16; back = sk.at(D(158)[None], .03)[0]
    path = smooth_path(np.array([back, back + [0, -.05, -.035], [0, h.J["neck"][1] + .03, back[2] - .035], [0, low, back[2] - .005]]), 24); wt = hair.chain(h, path, 4)
    H.W = [np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) for w in H.W]; zn = h.J["neck"][2] - .075
    rows = 17
    for i in range(rows):
        s = i / (rows - 1); a = 64 + 108 * s
        for side in (0, -1, 1, 0, -.5, .5)[:5 if i % 2 else 4]:
            d = D(a + r.uniform(-4, 4)) + np.array([side * .17 + r.uniform(-.05, .05), 0, 0]); d /= np.linalg.norm(d); p = sk.at(d[None], .002)[0]; n = 11
            L = (.15 + .23 * s) * k * r.uniform(.82, 1.15) * (1 - .12 * abs(side)); v = d * (1.05 - .35 * s) + np.array([side * .16 + r.uniform(-.08, .08), .30 * (1 - s), -.52 - .1 * s + r.uniform(-.12, .12)]); v /= np.linalg.norm(v); P, N = [p], [d]; g = 3.6 + 4.2 * s
            for j in range(1, n):
                t = j / (n - 1); v = v + np.array([side * .010, -g * .1 * (.25 + t), -.03 + .09 * t * s]); v /= np.linalg.norm(v); p = p + v * L / (n - 1); o = p - sk.C; m = np.linalg.norm(o); lim = sk.rad((o / m)[None])[0] + .015 + .012 * (1 - abs(side))
                if p[1] > sk.C[1] - .09 and m < lim: p = sk.C + o * lim / m
                if p[1] < sk.C[1] - .05: p[2] = min(p[2], zn - .006 * (side == 0))
                P.append(p.copy()); nn = o * [1, .4, 1]; nn /= np.linalg.norm(nn); nn = nn - v * (nn @ v); N.append(nn / max(np.linalg.norm(nn), 1e-6))
            P, N = np.array(P), np.array(N); x = np.clip((top - P[:, 1]) / (top - low), 0, 1) * smooth(sk.C[2] + .02, sk.C[2] - .05, P[:, 2])
            H.lock(P, N, r.uniform(.034, .050) * k, .42, None, wt(x), seg=3, C=np.repeat(P * [0, 1, 1] - [0, .02, 0], 4, 0), prof=lambda t: smooth(-.25, .22, t) * (1 - .88 * smooth(.55, 1.03, t)))
    return dyed(H, look["dye"])


def mask(h, g, sk, ey):
    """A half mask pushed up on the forehead, with a fin at each temple. ids: 0 front, 1 band behind, 2 fins."""
    m, n = 35, 11; az = np.linspace(-84, 84, m); V, A = [], []; c = np.cos(np.radians(az * 90 / 84))
    lo = 19 + 14 * c ** .8 - 3.0 * np.exp(-(az / 9) ** 2); hi = 36 + 42 * c ** .9
    for t in np.linspace(0, 1, n):
        el = lo + (hi - lo) * t; o = .0130 + .003 * (1 - t) ** 2 * c + .007 * np.exp(-(az / 11) ** 2) * (1 - t) ** 1.6 + .004 * np.exp(-((np.abs(az) - 27) / 13) ** 2) * np.exp(-((t - .74) / .16) ** 2)
        eye = np.exp(-((np.abs(az) - 26) / 11) ** 2 - ((t - .45) / .20) ** 2); V.append(sk.at(hair.direction(az, el), o - .005 * eye)); A.append(np.stack([az, np.full(m, t), 0 * az], 1))
    V, A = np.concatenate(V), np.concatenate(A); X, F = slab(V, .003, m); g.add(X, F, rigid(h, len(X)), np.concatenate([A, A + [0, 0, 5]]), uv=flat_uv(np.concatenate([A, A + [0, 0, 5]]), F, .0021, .085), ft=F, id=0)
    b = np.linspace(82, 278, 34); e = 25 + 7 * np.cos(np.radians(b)); hw = 6 + 3.4 * np.abs(np.cos(np.radians(b * .92 + 14.4))) ** 3; V = np.concatenate([sk.at(hair.direction(b, e + q * hw), .0132 + .0018 * (abs(q) < .9)) for q in (-1, -.5, .5, 1)]); X, F = slab(V, .002, 34)
    B = np.stack([np.tile(b, 8), np.tile(np.repeat([0, .3, .7, 1.0], 34), 2), np.repeat([0, 5], 136)], 1); g.add(X, F, rigid(h, len(X)), B, uv=flat_uv(B, F, .0021, .03), ft=F, id=1, boost=.6)
    for sd in (1, -1):
        for j, (a0, e0, L, w) in enumerate(((60, 45, .125, .046), (74, 27, .082, .034))):
            p = sk.at(hair.direction(np.float64(sd * a0), np.float64(e0))[None], .008)[0]; e1 = np.array([0, .62, -.78]); e2 = np.array([sd * .62, .78, -.05]); e2 /= np.linalg.norm(e2); T = np.linspace(0, 1, 8)
            C = p + e2 * (L * .72 * T - .012)[:, None] + e1 * (L * .75 * T ** 1.8)[:, None]; hw = w * (1 - T) ** .75 + .0008; s = np.array([-sd * .58, .30, -.76]); nn = np.cross(e2, s); nn /= np.linalg.norm(nn)
            V = np.concatenate([C + s * (hw * x)[:, None] + nn * (.0045 * (1 - T) + .0006)[:, None] * z for x, z in ((1, 0), (0, 1), (-1, 0), (0, -1))]); F = [[8 * a + i, 8 * a + i + 1, 8 * ((a + 1) % 4) + i + 1, 8 * ((a + 1) % 4) + i] for a in range(4) for i in range(7)]
            F = flip_out(V, F, C[3]); B = np.stack([np.tile(T, 4), np.repeat([1., 0, -1, 0], 8), np.full(32, float(j))], 1); g.add(V, F, rigid(h, 32), B, uv=[np.stack([B[f][:, 0] * L, B[f][:, 1] * w], 1) for f in F], ft=F, id=2)


def flat_uv(A, F, kx, ky): return [np.stack([A[f][:, 0] * kx, A[f][:, 1] * ky], 1) + (np.array([0, .2]) if A[f][:, 2].min() > 2 else 0) for f in F]


def marisol_v2_b(): return marisol_v2("comet")


def marisol_v2(kind="main"):
    sp = MARISOL; o = MARISOL_LOOKS[kind]; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h); sk = h.skull; H = crest(h, sp["hair"]); J = h.J; press(h, hair.line(hair.HAIRLINE_F))
    knee = J["l-knee"][1]; hp = J["l-upper-leg"][1]; ys = hp - .165 if o["leg"] == "short" else knee - .14; y1 = hp - .16; hem_bones(h, y1, .17)
    ay = J["l-ankle"][1]; tall = min(knee - .075, ay + .285) - ay; D = Dress(h); t = D.t; col = {k: rgb(v) for k, v in o.items() if len(v) == 6}; yw = J["spine-4"][1] + .035; sh = J["l-shoulder"][1]; cz = J["spine-3"][2]
    # tights, short or long
    f = lambda v: soft_min(yw + .01 - v[:, 1], v[:, 1] - ys); s = t.cut(f(t.v)).main(); s.v = s.v + s.normals() * .0038; bot = s; s = s.rim(.012, .003); g = Garment(h, "bottom"); c = np.array([s.v[q].mean(0) for q in s.F])
    g.add(s.v, s.F, s.M @ h.W, panel=(c[:, 0] > 0) * 1 + (c[:, 2] > J["l-upper-leg"][2]) * 2, id=0); legs = [bot.v[l] for l in geo.boundary(bot.F) if bot.v[l][:, 1].mean() < yw - .05]
    # a short open skirt that hangs from the belt and flies when she turns
    e0 = lambda t: .50 + .62 * t ** 1.3; V, F, W, A = flap(h, yw - .012, y1, e0, lambda t: 2 * np.pi - e0(t), .062, .012, 58, 10); W = hang(h, V, W, y1); sa = Garment(h, "sash")
    sa.add(V, F, W, A, uv=[np.stack([A[q, 0] * .16, A[q, 1] * .2], 1) for q in F], ft=F, id=0)
    # top without sleeves, high at the neck
    nf = lambda v: neck_field(h, v, (.066, .066), .004, .055, .0); yh = yw - .004; top_f = lambda v, aw: soft_min(nf(v), armhole_field(h, v, aw, .022), v[:, 1] - yh); s = t.cut(top_f(t.v, D.aw)).main(); s.v = geo.even_edges(s.v, s.F, 10)
    s.v = geo.fair(s.v, s.F, 30, np.unique(np.concatenate(geo.boundary(s.F)))) + s.normals() * .0055; s0 = s; g2 = Garment(h, "top"); loops = geo.boundary(s0.F); arms = [s0.v[l] for l in loops if abs(s0.v[l][:, 0].mean()) > .1]; nl = [s0.v[neck_loop(s0.v, s0.F, h)]]
    s = s.rim(.010, .0035); c = np.array([s.v[q].mean(0) for q in s.F]); zc = J["l-shoulder"][2] - .004; g2.add(s.v, s.F, s.M @ h.W, panel=(c[:, 2] > zc) * 1, id=0)
    # tape on both wrists, a pad on the right elbow
    La = h.arm(J["l-hand"][None])[0][0]; Le = np.linalg.norm(J["l-elbow"] - J["l-shoulder"]); tg = Garment(h, "guards"); ta = h.arm(t.v)[0]
    for i, (a0, b0, e, sd) in enumerate(((La - .085, La - .004, .0030, 0), (Le - .062, Le + .062, .0065, -1))):
        q = t.cut(np.where((D.aw > .5) & ((t.v[:, 0] * sd > 0) | (sd == 0)), soft_min(ta - a0, b0 - ta), -.1)); q.v = q.v + q.normals() * (e + (.006 * np.exp(-((h.arm(q.v)[0] - Le) / .035) ** 2) if sd else 0) * np.ones(len(q.v)))[:, None]; q = q.rim(.006, .0025); tg.add(q.v, q.F, q.M @ h.W, id=i)
    D.hide(np.where(h.arm(h.v)[1] < .12, soft_min(h.arm(h.v)[0] - La + .085, La - .004 - h.arm(h.v)[0]), -1), .012, arms=True)
    for sd in (1, -1):  # the rolled top of a boot
        yt = J["l-ankle"][1] + tall; q = t.cut(np.where(t.v[:, 0] * sd > 0, soft_min(t.v[:, 1] - yt + .016, yt + .012 - t.v[:, 1]), -.1)).main(); q.v = q.v + q.normals() * .0098; q = q.rim(.005, .0055); tg.add(q.v, q.F, q.M @ h.W, id=2)
    # belt with the plates
    lp = girdle(h, yw + .002, 72, .0095); bw = nearest_w(lp, t.v, t.M @ h.W); b = band(h, lp, bw, np.array([0, 1.0, 0]), .052, .0034); bg = Garment(h, "belt")
    bg.add(b[0], b[1], b[2], np.c_[np.tile(np.arange(72) / 72, 6), np.repeat([-.5, -.5, -.3, .3, .5, .5], 72), np.zeros(432)], uv=b[3], ft=b[4], id=0); PV, PF, PU, PW, n = [], [], [], [], 0
    for a, rx, ry, u0 in ((0, .078, .055, 0), (.72, .034, .034, .5), (-.72, .034, .034, .5), (1.25, .027, .027, .5), (-1.25, .027, .027, .5)):
        i = int(round(a / (2 * np.pi) * 72)) % 72; p = lp[i]; nn = np.array([np.sin(a), .03, np.cos(a)]); v, q, u = plate(p + nn * .004, nn, np.array([0, 1.0, 0]), rx, ry, .009, 28 if a == 0 else 14); PV.append(v); PF += [[x + n for x in z] for z in q]; PU.append(u * [.5, 1] + [u0, 0]); PW.append(nearest_w(np.tile(p, (len(v), 1)), t.v, t.M @ h.W)); n += len(v)
    PU = np.concatenate(PU); D.parts.append(Part("gold", np.concatenate(PV), PF, [PU[q] for q in PF], np.concatenate(PW), {}, dict(color=belt_picture(col), rough=.30, metal=.75)))

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); fr = z > zc; c = np.broadcast_to(col["top"], P.shape).copy(); lim = .092 + .50 * np.maximum(y - yw - .12, 0) - .022 * np.exp(-((y - yw - .03) / .07) ** 2)
        big = star(x, y - (sh - .125), .070) * fr; sp_ = np.maximum(spangle(np.where(fr, x, x + 5), y, .036, .0085, 3), -1) * (np.hypot(x, y - sh + .125) > .078); sp_ = np.where(np.abs(N[..., 1]) > .72, -1, sp_)
        c = mix(c, col["star"], smooth(0, .0008, sp_)); d = ax - lim; c = mix(c, col["side"], smooth(-.0008, .0008, d) * (y < sh - .05)); c = mix(c, col["trim"], smooth(.0042, .0032, np.abs(d)) * (y < sh - .05))
        c = mix(c, col["side"], smooth(-.0075, -.0065, big) * fr * (big != 0)); c = mix(c, col["star"], smooth(0, .0008, big) * fr); c = mix(c, col["star"] * [1, .82, .55], smooth(.0, .001, big) * smooth(.4, .6, np.sin(np.arctan2(x, y - sh + .125) * 5) * .5 + .5) * .5 * fr)
        e = np.minimum(edge_dist(P, nl), edge_dist(P, arms)); tr = smooth(.0098, .0088, e); c = mix(c, col["trim"], tr); h1 = .0009 * tr + .00003 * np.sin(x * 2400) * np.sin(y * 2400) - .0008 * smooth(.0016, .0004, np.abs(np.abs(d) - .0042)) * (y < sh - .05) + .0008 * smooth(-.001, .001, big) * fr
        fo = fbm(np.stack([x * 11, y * 6 + ax * 8, z * 11], -1), 3, 4); return c * (1 + .05 * fo)[..., None], h1 + .0016 * fo

    def paint_bottom(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); out = (np.abs(x) > np.abs(L[..., 0])) & (y < hp + .06); dz = z - L[..., 2] + .004; c = np.broadcast_to(col["short"], P.shape).copy()
        st = smooth(.0275, .0265, np.abs(dz)) * out; c = mix(c, col["short2"], st); c = mix(c, col["star"], smooth(.0335, .0325, np.abs(dz)) * smooth(.0275, .0285, np.abs(dz)) * out); w = (y / .052) % 1 - .5; c = mix(c, col["star"], smooth(0, .0008, star(dz, w * .052, .0195)) * out)
        e = edge_dist(P, legs); c = mix(c, col["star"], smooth(.0135, .0125, e)); fo = fbm(np.stack([x * 10, y * 6, z * 10], -1), 3, 9)
        return c * (1 + .06 * fo)[..., None], .0018 * fo + .0006 * smooth(.0135, .0125, e) - .0007 * smooth(.0016, .0004, np.abs(np.abs(dz) - .0335)) * out + .00003 * np.sin(x * 2400 + z * 2400) * np.sin(y * 2400)

    def paint_sash(P, N, i, A):
        a, t_ = P[..., 0], P[..., 1]; L = yw - .012 - y1; c = np.broadcast_to(col["sash"], P.shape).copy(); c = mix(c, col["star"] if kind == "main" else col["lining"], smooth(0, .001, spangle(a * .165 + 3, t_ * L, .042, .0115, 8))); w = P[..., 2]; e = np.minimum((1 - t_) * L, np.minimum(w, 1 - w) * (2 * np.pi - 2 * e0(t_)) * .165)
        c = mix(c, col["lining"], smooth(.0125, .0115, e)); return c, .0008 * smooth(.0125, .0115, e) + .0016 * np.sin(a * 24) * smooth(.2, .9, t_)

    def paint_guards(P, N, i, A):
        ta = A["arm"]; c = np.broadcast_to(col["tape"], P.shape) * (1 - .06 * (np.sin(ta * 620 + P[..., 2] * 60) > .8))[..., None]; k = i == 1; c = np.where(k[..., None], col["pad"], c); fz = np.abs(ta - Le); s1 = star(P[..., 2] - J["r-elbow"][2], (ta - Le), .024) * (N[..., 2] < .2)
        c = np.where((k & (fz > .050))[..., None], col["star"], c); c = np.where((i == 2)[..., None], col["boot2"], c); return c, np.where(k, .0006 * np.sin(ta * 900) * (fz > .035), .0005 * np.sin(ta * 620 + P[..., 2] * 60))

    def paint_belt(P, N, i, A): return np.broadcast_to(rgb("241a2c"), P.shape) * (1 + .12 * noise(np.stack([P[..., 0] * 300, P[..., 1] * 12, 0 * P[..., 0]], -1), 2))[..., None], .0005 * smooth(.05, .0, np.abs(np.abs(P[..., 1]) - .4))

    # gloves and boots
    gs, u, oo = glove(D, "l"); g3 = Garment(h, "glove"); g3.add(gs.v, gs.F, gs.M @ h.W, panel=hand_panels(h, gs, "l"), id=0)

    def paint_glove(P, N, i, A):
        x = (P - oo) @ u; c = np.broadcast_to(rgb("f9f7f3"), P.shape).copy(); back = N @ palm_normal(h, "l"); tab = (back < -.35) & (x > -.006) & (x < .022); c = np.where(tab[..., None], col["side"], c); return c, knit(P, 1800, .00006) + .0005 * tab + .0006 * fbm(P * 120, 2, 3)
    shoes = footwear(D, lambda p, ay: ay + tall + .018 * smooth(.0, .05, p[:, 2]), sole=.020, ease=.0055, wide=.006, laces=4, paint=ring_boot(col, tall, ay), size=1024)
    D.hide(np.where(D.base_w("foot", "ball", "calf") > .5, ay + tall - h.v[:, 1], -1), .02)
    ba = D.base_w(*ARM); D.hide(np.where(edge_dist(h.v, [s0.v[l] for l in loops]) > .018, top_f(h.v, ba), 0), .004, arms=True); D.hide(f(h.v), .02); tuck(h, lambda v: top_f(v, ba), [(s0.v, s0.F)]); tuck(h, f, [(bot.v, bot.F)])
    mg = Garment(h, "mask"); mask(h, mg, sk, J["l-eye"][1])

    def paint_mask(P, N, i, A):
        a, t_, l = P[..., 0], P[..., 1], P[..., 2]; c = np.broadcast_to(col["mask"], P.shape).copy(); ax = np.abs(a); x, y = (ax - 27) / 14.5, (t_ - .45 - .10 * (ax - 27) / 14) / .175; hole = 1 - np.hypot(x * (1 - .25 * np.sign(x) * np.abs(x)), y)
        fl = 1 - np.hypot((ax - 29) / 27, (t_ - .47 - .22 * (ax - 24) / 20) / (.36 + .07 * np.sin(ax * .42))); c = mix(c, col["mask3"], smooth(0, .03, fl)); c = mix(c, col["mask2"], smooth(-.30, -.27, hole)); c = mix(c, rgb("120c14"), smooth(-.02, .02, hole))
        c = mix(c, col["mask2"], smooth(.075, .065, np.minimum(t_, 1 - t_)) + smooth(80, 80.6, ax)); s1 = star(a * .0021, (t_ - .76) * .085, .0135); c = mix(c, col["mask2"], smooth(0, .0006, s1)); hh = .0010 * smooth(0, .03, fl) + .0010 * smooth(-.30, -.27, hole) - .003 * smooth(-.02, .02, hole) + .0009 * smooth(.075, .065, np.minimum(t_, 1 - t_))
        c = np.where((l > 2.5)[..., None], col["mask"] * .45, c); b = i == 1; c = np.where(b[..., None], mix(np.broadcast_to(col["mask2"], P.shape), col["mask"], smooth(.2, .22, t_) * smooth(.8, .78, t_)), c)
        w = np.abs(t_); c = np.where((i == 2)[..., None], mix(np.where((l > .5)[..., None], col["mask2"], col["mask3"]), col["mask"], smooth(.62, .55, w + .5 * smooth(.4, 1, P[..., 0]))), c); return c, np.where(i == 0, hh, 0)
    D.thin = dict(glove=.45, shoes=.52, top=.50, bottom=.55, guards=.5); D.mats = dict(sash=dict(double=True), top=dict(nq=84, rough=.7), shoes=dict(nq=82, rough=.5), bottom=dict(nq=82, rough=.6), mask=dict(rough=.42)); D.clear = {"bottom": ("sash",)}
    hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_top, 1024), bottom=(g, paint_bottom, 1024), sash=(sa, paint_sash, 512), guards=(tg, paint_guards, 256), belt=(bg, paint_belt, 256), glove=(g3, paint_glove, 256), shoes=shoes, mask=(mg, paint_mask, 512))


def belt_picture(col, size=512):
    """Two pictures side by side: the main plate and the small ones."""
    y, x = np.mgrid[0:size, 0:size] / size; y = 1 - y; big = x < .5; u, v = np.where(big, x * 2, x * 2 - 1) * 2 - 1, y * 2 - 1; r = np.hypot(u, v); g = rgb("f4c552"); c = np.broadcast_to(g, (size, size, 3)) * (1 + .10 * fbm(np.stack([u * 5, v * 5, 0 * u], -1), 3, 2))[..., None]
    c = mix(c, g * .45, smooth(.03, .015, np.abs(r - .84))); c = mix(c, rgb("8f1f4d"), smooth(.80, .79, r) * .85); c = mix(c, g * [1.05, 1.02, .9], smooth(0, .015, star(u, v, .66))); c = mix(c, g * .5, smooth(.02, .008, np.abs(star(u, v, .66))))
    ray = np.sin(np.arctan2(v, u) * 24) > 0; c = np.where(((r > .85) & (r < .95) & ray)[..., None], c * .72, c); c = mix(c, rgb("1fc2c0"), smooth(.17, .15, r)); c = mix(c, rgb("d9fffb"), smooth(.05, .03, np.hypot(u + .05, v - .06))); return np.clip(c, 0, 1)


def ring_boot(col, tall, ay):
    """High laced boots for the ring, with a golfer's sole."""
    def f(P, N, i, A, F):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; L, B = F["L"], F["back"]; c = np.broadcast_to(col["boot"], P.shape).copy(); h1 = .0008 * fbm(P * 50, 3, 2); zf = .036 + np.interp(y, [ay, ay + .05, ay + tall], [.02, -.004, .004]); shin = (N[..., 2] > .25) & (y > ay - .01); tg = (np.abs(x) < .0125) & (shin | ((z > .035) & (N[..., 1] > .25)))
        c = mix(c, col["boot2"], smooth(.0205, .0195, np.abs(x)) * (shin | ((z > .035) & (z < .125) & (N[..., 1] > .25)))); c = np.where(tg[..., None], col["boot"] * .72, c)
        q = (y - ay) / .021; k = q % 1 - .5; la = smooth(.0024, .0016, np.abs(np.abs(k * .021) - np.abs(x) * .55)) * (np.abs(x) < .017) * shin; c = mix(c, rgb("fbf7ee"), la); h1 = h1 + .0012 * la
        s1 = star(z - .004 - .02 * (y - ay), y - ay - tall * .60, .034) * (np.abs(N[..., 0]) > .5) * (x > 0); c = mix(c, col["boot2"], smooth(0, .001, s1) * (x > 0) * (np.abs(N[..., 0]) > .5)); top = y - ay - tall; c = mix(c, col["boot2"], smooth(-.017, -.016, top)); toe = z - (L - .075 + 14 * x ** 2); c = mix(c, col["boot2"], smooth(-.0008, .0008, toe)); c = mix(c, col["boot2"], smooth(.0008, -.0008, z - (B + .026)) * (y < ay + .02))
        for q2 in (toe, top + .0165): h1 = h1 - .001 * smooth(.0014, .0003, np.abs(q2))
        so = np.broadcast_to(col["sole"], P.shape).copy(); so = mix(so, col["boot2"], smooth(.0014, .0007, np.abs(y + .003))); so = np.where((y > .015)[..., None], col["boot"] * .8, so); tr = N[..., 1] < -.6; so = np.where(tr[..., None], col["sole"] * .7, so); c = np.where((i == 1)[..., None], so, c); c = np.where((i == 2)[..., None], rgb("fbf7ee"), c)
        return c, np.where(i == 0, h1, 0)
    return f


# ---------------------------------------------------------------- Ignatius Vell, stage magician

IGNATIUS = dict(
    macro=dict(gender=1, age=.76, muscle=.40, weight=.30, height=.74, proportions=.55, race={"caucasian": 1.0}),
    detail={"head-rectangular": .30, "head-oval": .45, "head-scale-vert-incr": .25, "head-fat-decr": .55, "head-scale-horiz-decr": .15, "eye-scale-incr": .85, "eye-corner2-down": .10, "eye-height2-incr": .1,
            "nose-hump-incr": .50, "nose-scale-vert-incr": .25, "nose-scale-depth-incr": .25, "nose-point-down": .12, "nose-scale-horiz-decr": .30, "nose-point-width-decr": .4, "nose-nostrils-angle-up": .2,
            "mouth-scale-horiz-incr": .10, "mouth-angles-up": .40, "cheek-bones-incr": .8, "cheek-volume-decr": .40, "chin-width-decr": .30, "chin-prominent-incr": .35, "chin-height-incr": .2, "chin-triangle": .4,
            "eyebrows-trans-up": .25, "eyebrows-angle-up": .20, "ear-scale-incr": .25, "neck-scale-horiz-decr": .15, "neck-scale-vert-incr": .4, "neck-double-decr": .3},
    style=dict(head=1.17, eye=1.27, hand=.915, foot=1.05, eye_open=.0),
    mood={"mouthSmileLeft": .35, "mouthSmileRight": .50, "browOuterUpLeft": .55, "browOuterUpRight": .20, "browInnerUp": .25, "eyeSquintLeft": .12, "eyeSquintRight": .18},
    seed=41, scale=.93,
    look=dict(tone="dcab8b", light="ecc3a4", warm="b87257", blush="c46a55", blush_k=.38, nose_k=.35, lip="a3605a", lip_k=.55, liner_k=.85, liner=.0026, shadow="8a5a55", shadow_k=.35, size=1024, ao=.35,
              src="old_caucasian_male/old_lightskinned_male_diffuse.png", detail=.30, **dict(SMILE, soft=80), moods={"smirk": {"mouthSmileLeft": .42, "cheekSquintLeft": .15, "browOuterUpLeft": .6, "mouthPressRight": .2}}, iris=.60, pupil=.4, eye=("1c2a2a", "4d7f78", "b4d9c8"), hairline=[(0, 40), (10, 45), (24, 57), (36, 55), (48, 36), (60, 22), (71, 2), (78, -12), (84, -3), (92, 7), (106, 1), (118, -10), (135, -28), (180, -40)],
              brow=dict(pts=[(.18, .27, .058), (.40, .37, .068), (.66, .42, .050), (.94, .28, .012)], col="1d1615", n=560, hair=6), lash=.50, lash_shut=.003, lash_spikes=(7, 0), lash_base=.6, scalp="171214", scalp_k=.93),
    hair=dict(col=("060507", "16131a", "3d3947"), grey=("6c6a6e", "bab7b6"), root=.1, tip=.05, sheen=.55, rough=.32, seed=19, contrast=.8, round=.7),
)

IGNATIUS_LOOKS = {
    # what is left of the evening wear
    "main": dict(coat="1b1a2b", satin="0f0e17", lining="b3132b", vest="7a1230", vest2="d9a441", trouser="24222e", stripe="6f6a7c", tie="b3132b", shoe="16141c", spat="f1ece0", hat=None, gold="e9bd55", square="b3132b"),
    # the matinee, with the hat
    "cream": dict(coat="efe4c8", satin="fbf5e6", lining="1d6b52", vest="1f7a5c", vest2="e9bd55", trouser="d8cba9", stripe="b3a27c", tie="1d6b52", shoe="7a4a26", spat="fbf5e6", hat="efe4c8", gold="e9bd55", square="1f7a5c"),
}


def slick(h, look):
    """Combed flat with something out of a tin. The dye stops at the temples."""
    H = hair.Hair(h); r = H.rng; ln = hair.line(h.spec["look"]["hairline"]); tie = (180, 42); C = hair.direction(np.float64(180), np.float64(2)); sk = H.sk
    H.cap(ln, tie, cols=110, rows=13, lift=.008, ridge=.0026, k=33, stop=.97, puff=.004)
    V = np.concatenate(H.V)  # where the shell folds behind the ear, faces still look outwards
    for q, f in enumerate(H.F):
        if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f].mean(0) - sk.C) < 0: H.F[q], H.U[q] = f[::-1], H.U[q][::-1]
    for g in (1, -1):
        for q, (az, el, L, w) in enumerate([(x, float(ln(x)) + 2, .20, .030) for x in (4, 13, 23, 33)] + [(45, 36, .17, .030), (51, 30, .15, .028), (57, 23, .14, .028), (62, 16, .12, .026), (67, 9, .10, .024), (98, 8, .15, .034), (108, 4, .13, .034)]):
            grey = 44 < az < 80; col = 3 if grey else q % 3
            def flow(d, t, g=g): f = C - d * (C @ d); f /= np.linalg.norm(f); return f + np.array([g * .22 * (1 - t), .16 * (1 - t), 0])
            H.scalp_lock(g * az, el, L * r.uniform(.92, 1.08), w * 1.15, flow, n=9, seg=3, lift=(.004, .0098, .0100, .008) if grey else (.004, .0112, .0120, .009), thick=.05 if grey else .12, col=col, prof=lambda t, e=.15 if grey else .6: smooth(-.5, .15, t) * (1 - .93 * smooth(e, 1.03, t)))
    part = H.part

    def f(look, *x, **k):
        p = part(look, *x, **k); c = p.mat["color"]; n = c.shape[0]; x_ = np.arange(n) / n; l = c.mean(-1, keepdims=True); l = np.clip(l / np.percentile(l, 94), 0, 1); a, b = (rgb(q) for q in look["grey"])
        g = mix(np.broadcast_to(a, c.shape), b, l[..., 0]) * (.75 + .25 * l); p.mat["color"] = np.where(((x_ > H.CAP + .75 * (1 - H.CAP)))[None, :, None], g, c); return p
    H.part = f
    return H


def waxed(h, look, name="moustache"):
    """A moustache drawn out sideways and turned up into two points. Follows the face morphs."""
    from skin import follow, onto_face
    H = hair.Hair(h); r = H.rng; m = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; yy = np.linspace(m[1] - .2 * s, m[1] - 1.5 * s, 240); z = onto_face(h, 0 * yy, yy)[:, 2]
    a = int(np.argmax(z[:130])); b = a + 6
    while z[b + 1] <= z[b]: b += 1
    c = b + 12 + int(np.argmax(z[b + 6:b + 50]))
    while z[c + 1] <= z[c]: c += 1
    y0, y1 = yy[b], yy[c]; dy = y0 - y1; zl = z[(b + c) // 2]; n = 21; t = np.linspace(0, 1, n)
    # one curve for each side: down along the lip, out past the cheek, then up and round
    K = [0, .20, .45, .68, .86, 1]; X = np.interp(t, K, [.0, .24, .56, .86, .98, .86]) * s; Y = y0 + np.interp(t, K, [-.42 * dy, -.60 * dy, -.85 * dy, -.55 * dy, .16 * s, .36 * s]); X, Y = (nd.gaussian_filter1d(q, 1.5, mode="nearest") for q in (X, Y))
    for g in (1, -1):
        f = onto_face(h, m[0] + g * X, Y)[:, 2]; P = np.stack([m[0] + g * X, Y, zl + .003 + .004 * np.exp(-(X / s / .12) ** 2) - .30 * X ** 2 / s], 1); P[:, 2] = np.maximum(P[:, 2], np.where(X < .5 * s, np.minimum(f, zl) + .002, -9))
        T = np.gradient(P, axis=0); T /= np.linalg.norm(T, axis=1, keepdims=True); F = np.array([g * .25, 0, 1.0]); F = F / np.linalg.norm(F); U = np.cross(T, F); U /= np.linalg.norm(U, axis=1, keepdims=True); N = np.cross(U, T); N *= np.sign(N[:, 2:3]); R = (.0100 * (1 - t) ** .55 + .0010) * (.25 + .75 * smooth(-.02, .14, t))
        for j in range(7):
            q = j / 7 * 2 * np.pi; o = N * np.cos(q) * .75 + U * np.sin(q); H.lock(P + o * R[:, None] * .62, o, .013, .30, j % 3, seg=2, C=np.repeat(P, 3, 0), prof=lambda t: (1 - .90 * smooth(.30, 1.02, t)))
    # a small tuft below the lip
    yb = y1 - .30 * s
    for i in range(7):
        u = (i - 3) / 3; q = np.linspace(0, 1, 7); x = m[0] + u * .10 * s * (1 - .75 * q); y = yb - .34 * s * q * (1 - .12 * abs(u)); P = onto_face(h, x, y); P[:, 2] = np.maximum(P[:, 2], P[0, 2] + .002) + .006 * np.sin(np.pi * np.clip(q + .1, 0, 1)) * (1 - .3 * abs(u)) + .004 * q ** 2; H.lock(P, np.tile([u * .5, 0, 1.0], (7, 1)), .011, .35, i % 3, seg=2, C=np.repeat(P - [0, 0, .03], 3, 0), prof=lambda t: smooth(-.6, .2, t) * (1 - .85 * smooth(.45, 1.02, t)))
    hair.pad_weights(H); p = H.part(dict(look, root=.05, seed=5), name, 256); i, w = h.bind(p.v, 6); p.morphs = follow(h, i, w); return p


def top_hat(sk, y_front, y_back, tall=.150, rim=.046):
    """A silk hat worn a little to one side. Rows of 40 points and what they are: 0 brim, 1 crown, 2 lid."""
    n = 40; a = np.arange(n) * 360 / n - 180; c, s = np.cos(np.radians(a)), np.sin(np.radians(a)); base = y_back + (y_front - y_back) * (.5 + .5 * c); R = head_ring(sk, a, base, .0135); ctr = np.array([0, 0, sk.C[2]]); V, A = [], []
    for k, dy, o, i in ((1, -.004, .0, 0), (1, -.004, rim * .55, 0), (1, .000, rim, 0), (1, .006, rim * 1.02, 0), (1, .004, rim * .55, 0), (1, .003, .004, 0), (1, .010, .001, 1), (.985, .040, .0, 1), (.965, tall * .55, 0, 1), (1.0, tall * .93, .004, 1), (1.01, tall, .006, 1), (.98, tall + .004, .002, 2), (.5, tall + .005, 0, 2), (.02, tall + .005, 0, 2)):
        curl = .022 * s ** 2 * max(o / rim, 0) ** 2 if i == 0 else 0; q = np.stack([R[:, 0] * k + s * o, (base if i == 0 else base + (base.mean() - base) * min(dy / .10, 1)) + dy + curl - .010 * c ** 2 * (i == 0) * max(o / rim, 0) ** 2, ctr[2] + (R[:, 2] - ctr[2]) * k + c * o], 1); V.append(q); A.append(np.stack([a, np.full(n, dy), np.full(n, float(i))], 1))
    V, A = np.concatenate(V), np.concatenate(A); F = geo.grid(14, n, True); G = [f for q, f in enumerate(F) if q < 5 * n]; K = F[5 * n:]; m = V.mean(0); K = flip_out(V, K, m)
    nz = lambda f: np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]])[1]; G = [f if (nz(f) < 0) == (q < 3 * n) else f[::-1] for q, f in enumerate(G)]
    p = np.array([0, y_back, sk.C[2]]); t = np.radians(-7); M = np.array([[np.cos(t), -np.sin(t), 0], [np.sin(t), np.cos(t), 0], [0, 0, 1]]); return (V - p) @ M.T + p, G + K, A, n


def bow(c, w=.060, d=.018):
    """A tied bow: two wings and a knot."""
    V, F, k = [], [], 0
    for g in (1, -1):
        t = np.linspace(0, 1, 7); hh = np.interp(t, [0, .25, .7, 1], [.007, .015, .0235, .0205]); zz = np.interp(t, [0, .4, 1], [.004, .008, .004]); R = []
        for i in range(7):
            q = np.arange(8) * np.pi / 4; R.append(np.stack([np.full(8, g * (.004 + w * t[i])), np.sin(q) * hh[i], d * .4 + np.cos(q) * zz[i] - .010 * t[i] ** 2], 1))
        P = np.concatenate(R + [[[g * (w + .003), 0, d * .4 - .010]]]) + c; G = geo.grid(7, 8, True) + [[48 + j, 48 + (j + 1) % 8, 56] for j in range(8)]; V.append(P); F += [[i + k for i in f] for f in flip_out(P, G, P[:56].mean(0))]; k += 57
    q = np.arange(8) * np.pi / 4; P = np.concatenate([np.stack([np.full(8, x), np.sin(q) * w, d * .5 + np.cos(q) * w * .9], 1) for x, w in ((-.0085, .008), (-.005, .0115), (.005, .0115), (.0085, .008))] + [[[-.0095, 0, d * .5]]]) + c; G = geo.grid(4, 8, True) + [[j, (j + 1) % 8, 32] for j in range(8)]; V.append(P); F += [[i + k for i in f] for f in flip_out(P, G, P.mean(0))]  # one end stays open: a closed piece cannot be unwrapped
    return np.concatenate(V), F


def ignatius_v2_b(): return ignatius_v2("cream")


def ignatius_v2(kind="main"):
    sp = IGNATIUS; o = IGNATIUS_LOOKS[kind]; h = body.Human(sp); h.bvh(); smooth_cheeks(h); h.bvh(); h.skull = hair.Skull(h); sk = h.skull; H = slick(h, sp["hair"]); J = h.J; press(h, hair.line(sp["look"]["hairline"])); col = {k: rgb(v) for k, v in o.items() if v}
    knee, hp, sh = J["l-knee"][1], J["l-upper-leg"][1], J["l-shoulder"][1]; y1 = knee + .045; hem_bones(h, y1, .19); D = Dress(h); t = D.t; yw = J["spine-4"][1] + .035; zc = J["l-shoulder"][2] - .004; cz = J["spine-3"][2]; La = h.arm(J["l-hand"][None])[0][0]; Le = np.linalg.norm(J["l-elbow"] - J["l-shoulder"]); white = rgb("fbf8f1")
    # narrow trousers with a pinstripe
    hem = J["l-ankle"][1] - .010; s, d = trousers(D, yw + .02, hem, .007, .066, .083, slack=-.03); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels_(h, rest, r.F), id=0); worn = (d, s.F)
    # white shirt: only the front, the collar and the sleeves are ever seen
    fs = lambda v, aw: soft_min(neck_field(h, v, (.080, .078), .004, .046, -.004), sleeve_field(h, v, aw, La - .002), v[:, 1] - yw); s1 = t.cut(fs(t.v, D.aw)).main(); s1.v = geo.even_edges(s1.v, s1.F, 10); aw1 = parts_of(h, s1)[0]; hold = np.unique(np.concatenate(geo.boundary(s1.F))); v = geo.fair(s1.v, s1.F, 25, hold); v = v + vnormals(v, s1.F) * .0055; ta = h.arm(v)[0]
    v = tube(v, arm_axis(h, v), np.interp(ta, [0, .1, Le, La - .05, La - .012], [0, .055, .053, .050, .036]) + .0022 * np.sin(ta * 190 + 40 * v[:, 2]) * (ta < La - .05), smooth(.35, .8, aw1)); s1.v = geo.relax(v, s1.F, 1, hold=hold)
    top_g = Garment(h, "shirt"); zin = np.array([(aw1[q].mean() > .4 and ta[q].min() > Le - .10) or (s1.v[q][:, 2].mean() > zc and np.abs(s1.v[q][:, 0]).mean() < .10) or s1.v[q][:, 1].mean() > sh + .02 for q in s1.F]); k = s1.keep(zin); aw2 = parts_of(h, k)[0]
    top_g.add(k.v, k.F, k.M @ h.W, panel=top_panels(h, k, k.v), id=0); lo = s1.v[neck_loop(s1.v, s1.F, h)]
    # a stand-up collar with turned corners, and the bow
    from mathutils.bvhtree import BVHTree
    L = resample(lo, 44); L = np.roll(L, -int(np.argmax(L[:, 2])), 0); L = L if L[11, 0] > 0 else np.roll(L[::-1], 1, 0); a = np.arange(44) / 44; e = np.minimum(a, 1 - a); w = nearest_w(L, s1.v, s1.M @ h.W); ctr = np.array([0, 0, L[:, 2].mean()]); out = (L - ctr) * [1, 0, 1]; out /= np.linalg.norm(out, axis=1, keepdims=True); lean = .10
    cV = np.concatenate([L + [0, y, 0] - out * (y * lean) + out * q for y, q in ((-.004, .0015), (.016, .0025), (.034, .002), (.0355, -.0005), (.016, -.0012), (.0, -.0012))]); cF = geo.grid(6, 44, True); cF = [f for q, f in enumerate(cF) if q % 44 not in (0, 43)]; cF = flip_out(cV, cF, cV.mean(0)); top_g.add(cV, cF, np.tile(w, (6, 1)), id=2)
    for g_ in (1, -1):
        p = L[2 if g_ > 0 else -2] + [0, .034, 0]; q = p + np.array([[0, 0, .003], [g_ * .032, -.004, -.004], [g_ * .013, -.026, .007]]); q2 = q - [0, 0, .002]; V = np.concatenate([q, q2]); F = flip_out(V, [[0, 1, 2], [3, 5, 4], [0, 1, 4, 3], [1, 2, 5, 4], [2, 0, 3, 5]], V.mean(0)); top_g.add(V, F, nearest_w(V, s1.v, s1.M @ h.W), id=2)
    bp = L[0] + [0, .006, .016]; V, F = bow(bp); top_g.add(V, F, np.tile(nearest_w(bp[None], s1.v, s1.M @ h.W), (len(V), 1)), V - bp, id=3); by = lo[:, 1].min()
    # waistcoat with a deep neck and two points
    ny = sh - .150; vf = lambda v, aw: soft_min(np.where(v[:, 2] > zc - .03, np.minimum(deep_neck(h, v, J["neck"][1] - ny, .080), .2), .05), armhole_field(h, v, aw, .030), v[:, 1] - (yw - .035 - .038 * np.exp(-((np.abs(v[:, 0]) - .040) / .026) ** 2) * (v[:, 2] > cz)))
    s2 = t.cut(vf(t.v, D.aw)).main(); s2.v = geo.even_edges(s2.v, s2.F, 6); s2.v = geo.fair(s2.v, s2.F, 25, np.unique(np.concatenate(geo.boundary(s2.F)))) + s2.normals() * .0125; ve = [s2.v[l] for l in geo.boundary(s2.F)]; r2 = s2.rim(.010, .004); vg = Garment(h, "vest"); keep = [(r2.v[q][:, 2].mean() > cz) for q in r2.F]; r2 = r2.keep(keep); c = np.array([r2.v[q].mean(0) for q in r2.F]); vg.add(r2.v, r2.F, r2.M @ h.W, id=0)
    b3 = BVHTree.FromPolygons(s2.v.tolist(), s2.F); BV, BF, n = [], [], 0
    for j in range(4):
        q = b3.ray_cast((0, ny - .024 - j * .040, 1), (0, 0, -1)); V, F = disc(np.array(q[0]), np.array(q[1]), .0068, .004); BV.append(V); BF += [[i + n for i in f] for f in F]; n += len(V)
    # the coat: cut away in front, sleeves shortened to free the wrists
    open_ = lambda y: np.interp(y, [yw - .03, yw + .03, yw + .12, sh - .10, sh, sh + .06], [.150, .120, .085, .072, .060, .055]); Ls = Le + .020; yc = yw - .012
    def cf(v, aw):
        k = smooth(-.012, .03, v[:, 2] - zc) * (aw < .5); f = np.abs(v[:, 0]) - open_(v[:, 1]); return soft_min(neck_field(h, v, (.088, .086), .004, .03, .0), .25 * (1 - k) + f * k, sleeve_field(h, v, aw, Ls), v[:, 1] - yc)
    s3 = t.cut(cf(t.v, D.aw)).main(); s3.v = geo.even_edges(s3.v, s3.F, 14); aw3, _, W3 = parts_of(h, s3); bl = geo.boundary(s3.F); hold = np.unique(np.concatenate(bl)); v = geo.fair(s3.v, s3.F, 25, hold); v = v + vnormals(v, s3.F) * (.0185 + .004 * (1 - aw3))[:, None]; ta = h.arm(v)[0]; v = tube(v, arm_axis(h, v), np.interp(ta, [0, .1, Ls], [0, .070, .062]), smooth(.35, .8, aw3)); v = geo.relax(v, s3.F, 2, hold=hold)
    front = max(bl, key=lambda l: len(l) * (np.abs(v[l][:, 0].mean()) < .04)); fl = v[front]; nb = np.linalg.norm(v[:, None] - fl[None, ::2], axis=2).min(1); cr = v.copy(); d3 = drape(v, s3.F, h.v[:13380], h.bodyF, np.where(nb < .02, 1.0, .35 * smooth(.09, .02, nb)), 26, 4, .5, .3, gap=.012, shrink=-.02); d3 = geo.relax(d3, s3.F, 1, .4)
    r3, rr3 = seal(s3, cr, d3, .012, .004); cg = Garment(h, "coat"); cg.add(r3.v, r3.F, r3.M @ h.W, rr3, panel=top_panels(h, r3, rr3, zc), id=0); fr_l = [cr[front]]; N3 = vnormals(d3, s3.F)
    # satin lapels follow the edge and close behind the neck
    ed = edge_dist(cr, fr_l); wide = np.interp(cr[:, 1], [yw + .02, yw + .07, sh - .13, sh - .06, sh + .02], [-.01, .012, .056, .050, .034]); notch = .020 * np.exp(-((cr[:, 1] - (sh - .055)) / .010) ** 2) * (cr[:, 2] > zc); q = Sheet(s3.F, s3.M, d3 + N3 * .0055).cut(np.where(aw3 < .4, wide - notch - ed, -.1)); lr = Sheet(s3.F, s3.M, cr).cut(np.where(aw3 < .4, wide - notch - ed, -.1)); q.v, lr.v = (geo.even_edges(x.v, x.F, 8) for x in (q, lr)); r4, rr4 = seal(q, lr.v, q.v, .008, .0045); cg.add(r4.v, r4.F, r4.M @ h.W, rr4, id=1)
    for sd in (1, -1):  # turned-back cuffs show the lining
        q = Sheet(s3.F, s3.M, d3 + N3 * .0045).cut(np.where((aw3 > .5) & (cr[:, 0] * sd > 0), h.arm(cr)[0] - Ls + .046, -.1)).main(); q = q.rim(.006, .004); cg.add(q.v, q.F, q.M @ h.W, id=2)
    # tails with a red lining
    for sd in (1, -1):
        a0 = lambda t: np.interp(t, [0, .10, .35, 1], [1.02, 1.45, 1.95, 2.28]); a1 = lambda t: np.pi - .015 - .05 * t; V, F, W, A = flap(h, yc + .016, y1, a0, a1, .055, .024, 13, 14, 1.4); V = V * [sd, 1, 1]; F = F if sd > 0 else [f[::-1] for f in F]; W2 = nearest_w(V, d3, s3.M @ h.W); kk = smooth(0, .12, A[:, 1])[:, None]; W = W2 * (1 - kk) + W * kk; W = hang(h, V, W, y1)
        X, G = slab(V, .0045, 13); cg.add(X, G, np.concatenate([W, W]), np.concatenate([A + [0, 0, 0], A + [0, 0, 5]]), uv=[np.stack([np.tile(np.linspace(0, .16, 13), 28)[f], np.tile(np.repeat(np.linspace(0, .45, 14), 13), 2)[f]], 1) + np.array([.3, 0]) * (min(f) >= 182) for f in G], ft=G, id=3)
    for sd in (1, -1):  # two buttons at the back
        q = np.array([sd * .032, yc + .020, 0]); b4 = BVHTree.FromPolygons(d3.tolist(), s3.F).ray_cast((q[0], q[1] + .012, -1), (0, 0, 1)); V, F = disc(np.array(b4[0]), np.array(b4[1]), .008, .004); BV.append(V); BF += [[i + n for i in f] for f in F]; n += len(V)
    # watch chain
    P = np.array([(-.052, ny - .115, 0), (-.030, ny - .134, 0), (0, ny - .139, 0), (.030, ny - .130, 0), (.050, ny - .112, 0)]); P = smooth_path(P, 14); P = np.array([np.array(b3.ray_cast((x, y, 1), (0, 0, -1))[0]) + [0, 0, .003] for x, y, _ in P]); V, F = rod(P, .0016, False, 5); BV.append(V); BF += [[i + n for i in f] for f in F]; V = np.concatenate(BV); D.parts.append(Part("gold", V, BF, [np.zeros((len(q), 2)) + .5 for q in BF], nearest_w(V, s2.v, s2.M @ h.W), {}, dict(color=np.ones((8, 8, 3)) * col["gold"], rough=.28, metal=.9)))

    def paint_shirt(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ta = A["arm"]; c = np.broadcast_to(white, P.shape).copy(); arm = (ta > .10) & (np.abs(x) > .12); pl = (np.sin(x * 900) > .75) & (np.abs(x) < .07) & ~arm; c = c * (1 - .07 * pl)[..., None]; cu = ta > La - .062; c = c * (1 - .15 * smooth(.0015, .0005, np.abs(ta - La + .062)))[..., None]; h1 = cloth_folds(P, 1.3 * ~cu, 4) + .0005 * pl
        st = np.hypot(x, ((y - by + .03) / .034 % 1 - .5) * .034); c = mix(c, col["gold"], smooth(.0036, .0030, st) * ~arm * (z > zc) * (i == 0)); c = np.where((i == 3)[..., None], col["tie"] * (1 + .10 * np.sin(P[..., 0] * 700))[..., None], c); return c, np.where(i == 0, h1, 0)

    def paint_vest(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; e = edge_dist(P, ve); u, v = x / .030, y / .040; q = np.abs((u + .5 * np.floor(v)) % 1 - .5), np.abs(v % 1 - .5); m = np.hypot(q[0] - .5 + .5, q[1]); fi = smooth(.02, .0, np.abs(np.hypot(q[0], q[1]) - .28 - .08 * np.sin(np.arctan2(q[1], q[0]) * 4))) ; c = np.broadcast_to(col["vest"], P.shape) * (1 + .10 * np.sin(x * 1500 + y * 700))[..., None]
        c = mix(c, col["vest2"], .75 * smooth(.055, .035, np.abs(np.hypot(q[0], q[1]) - .27 - .09 * np.cos(np.arctan2(q[1], q[0]) * 4)))); c = mix(c, col["vest2"], smooth(.0042, .0034, e)); c = c * (1 - .45 * smooth(.0015, .0004, np.abs(x + .010)) * (y < ny))[..., None]; pk = np.abs(np.abs(x) - .062) < .026; c = c * (1 - .4 * smooth(.0014, .0005, np.abs(y - yw - .055 + .15 * (np.abs(x) - .06))) * pk)[..., None]
        return c, .0006 * smooth(.0042, .0034, e) - .0009 * smooth(.0018, .0004, np.abs(x + .010)) * (y < ny) + cloth_folds(P, .3)

    def paint_coat(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; c = np.broadcast_to(col["coat"], P.shape) * (1 + (.10 if kind == "main" else .035) * noise(P * 260, 3))[..., None]; h1 = cloth_folds(P, .9, 5) + .00006 * noise(P * 900, 2); bk = N[..., 2] < 0; ln = [np.where(bk, ax, 1), np.where(bk & (ta < .1), np.abs(ax - .070 - .30 * np.maximum(y - yw - .02, 0) ** 1.35), 1)]
        for q in ln: c = c * (1 - .40 * smooth(.0016, .0004, q) * (i == 0))[..., None]; h1 = h1 - .0012 * smooth(.0018, .0004, q) * (i == 0)
        pk = (np.abs(x - .098) < .024) & ~bk & (i == 0); hq = y - (sh - .125) + .10 * (x - .098); c = np.where((pk & (np.abs(hq) < .005))[..., None], col["satin"], c); sq = pk & (hq > .004) & (hq < .020 + .010 * np.sin((x - .098) * 190)); c = np.where(sq[..., None], col["square"] * (1 + .15 * np.sin(x * 600))[..., None], c)
        sa = np.broadcast_to(col["satin"], P.shape) * (1.15 + .25 * np.sin(y * 60 + x * 30))[..., None]; c = np.where((i == 1)[..., None], sa, c); li = np.broadcast_to(col["lining"], P.shape) * (1 + .10 * fbm(P * 40, 2, 6))[..., None]; c = np.where((i == 2)[..., None], li, c); h1 = np.where(i == 2, .0006 * fbm(P * 60, 2, 1), np.where(i == 1, 0, h1))
        w = P[..., 2]; inn = w > 2.5; w = np.where(inn, w - 5, w); tl = np.broadcast_to(col["coat"], P.shape) * (1 + (.08 if kind == "main" else .03) * noise(np.stack([x * 60, y * 200, 0 * x], -1), 3))[..., None]; e = np.minimum(np.minimum(w, 1 - w) * .13, (1 - y) * .4); tl = mix(tl, col["satin"], smooth(.0065, .0055, e) * .8); tl = np.where(inn[..., None], li * (1 - .3 * smooth(.0065, .0055, e))[..., None], tl); c = np.where((i == 3)[..., None], tl, c); h1 = np.where(i == 3, .002 * np.sin(w * 7) * y, h1)
        return np.clip(c, 0, 1), h1

    def paint_trouser(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); dx, dz = x - L[..., 0], z - L[..., 2]; th = np.arctan2(dx, dz); c = np.broadcast_to(col["trouser"], P.shape) * (1 + .06 * noise(P * 400, 3))[..., None]; st = np.abs((th / (2 * np.pi) * 30) % 1 - .5) * .014; c = mix(c, col["stripe"], .8 * smooth(.0011, .0005, st)); out = np.abs(x) > np.abs(L[..., 0]); c = mix(c, col["satin"], smooth(.0085, .0075, np.abs(dz + .004)) * out)
        return c, cloth_folds(P, .8, 5) + .0016 * smooth(.004, .0, np.abs(dx)) * (np.abs(dz) > .02) * smooth(hp + .02, hp - .1, y)
    # shoes with spats
    base = golf_shoe(col["shoe"], col["spat"], rgb("0c0b10"), col["spat"], sole=(.20, .16, .13), saddle=False)

    def paint_shoe(P, N, i, A, F):
        c, h1 = base(P, N, i, A, F); x, y, z = P[..., 0], P[..., 1], P[..., 2]; sp_ = (i == 0) & (z < .070 - 12 * x ** 2 + .15 * y) & (y > .012 + .010 * smooth(.02, -.03, z)); c = np.where(sp_[..., None], col["spat"] * (1 + .04 * noise(P * 300, 2))[..., None], c)
        for k in range(4): r_ = np.hypot(z - .006, y - .030 - k * .018); c = mix(c, rgb("1a1820"), smooth(.0042, .0034, r_) * (x > .01) * ((i == 0) | (i == 3)))
        c = np.where((i == 2)[..., None], col["spat"] * .98, c); return c, np.where(sp_, .0002 * noise(P * 500, 1), h1)
    shoes = footwear(D, "low", sole=.018, ease=.005, wide=.004, laces=0, sock=(-.005, .055), heel=.006, paint=paint_shoe, size=512); hands = Garment(h, "gloves"); info = []
    for sd in "lr": gs, u, oo = glove(D, sd); hands.add(gs.v, gs.F, gs.M @ h.W, panel=hand_panels(h, gs, sd), id=0 if sd == "l" else 1); info.append((u, oo, palm_normal(h, sd)))

    def paint_gloves(P, N, i, A):
        c = np.broadcast_to(white, P.shape).copy(); h1 = knit(P, 1800, .00005)
        for k, (u, oo, pn) in enumerate(info):
            q = P - oo; x = q @ u; back = N @ pn < -.3; s_ = np.cross(u, pn); w_ = q @ s_
            for off in (-.016, 0, .016): ln = smooth(.0012, .0004, np.abs(w_ - off)) * back * (x > .012) * (x < .066) * (i == k); c = c * (1 - .28 * ln)[..., None]; h1 = h1 + .0006 * ln
        return c, h1
    ba = D.base_w(*ARM); D.hide(fs(h.v, ba) - .022, .010, arms=True); D.hide(np.where(vf(h.v, ba) > 0, .1, -1), .02); D.thin = dict(gloves=.42, shoes=.5, shirt=.62, vest=.7, coat=.58, bottom=.5); D.mats = dict(coat=dict(nq=82, rough=.62), vest=dict(rough=.5), shirt=dict(double=True), shoes=dict(rough=.35), gloves=dict(rough=.7)); D.clear = {"shirt": ("coat",)}
    cloth = dict(coat=(cg, paint_coat, 1024), vest=(vg, paint_vest, 512), shirt=(top_g, paint_shirt, 512), bottom=(g, paint_trouser, 1024), gloves=(hands, paint_gloves, 512), shoes=shoes)
    if o["hat"]:
        V, F, A, n_ = top_hat(sk, J["l-eye"][1] + .102, sk.C[1] + .050); hg = Garment(h, "hat"); hg.add(V, F, rigid(h, len(V)), A, uv=[np.stack([np.where((A[q, 0] < -90) & (np.ptp(A[q, 0]) > 180), A[q, 0] + 360, A[q, 0]) / 57 * .10, np.repeat(np.cumsum([0, .03, .025, .006, .025, .03, .008, .03, .05, .06, .012, .006, .05, .05]), n_)[q]], 1) for q in F], ft=[[i + (10 ** 6 if np.ptp(A[q, 0]) > 180 and A[i, 0] < -90 else 0) for i in q] for q in F], id=0)

        def paint_hat(P, N, i, A):
            a, y, w = P[..., 0], P[..., 1], P[..., 2]; c = np.broadcast_to(col["hat"], P.shape) * (1 + .03 * noise(np.stack([a * 1.5, y * 60, 0 * a], -1), 2))[..., None]; bd = (w > .5) & (y < .040); c = np.where(bd[..., None], col["vest"], c); card = (np.abs(a - 58) < 9) & (w > .5) & (y > .006) & (y < .066 + .0008 * (a - 58)); c = np.where(card[..., None], rgb("fdfbf5"), c); he = np.hypot((a - 58) * .0019, y - .044) < .0055; c = np.where((card & he)[..., None], rgb("c21f35"), c); return c, 0 * a
        cloth["hat"] = (hg, paint_hat, 512)
    h.extra = [lambda h, D: [waxed(h, dict(sp["hair"], sheen=.4))]]; hair_pad(H, h); return h, D, H, cloth


def leg_panels_(h, rest, F):
    c = np.array([rest[q].mean(0) for q in F]); ax = leg_axis(h, c); return (c[:, 0] > 0) * 1 + (c[:, 2] > ax[:, 2]) * 2
