# SPDX-License-Identifier: Apache-2.0
"""The bridge engineer, the ice fisher and the shepherd who carries his bag."""
import numpy as np
from scipy import ndimage as nd
import body, geo, hair, skin
from cast import ARM, Dress, Garment, Part, Sheet, cloth_folds, deep_neck, footwear, golf_shoe, hair_pad, leg_panels, paint_trousers, rigid, top_panels, trousers
from cast_b import Bits, layer, on_cloth, round_lock, sleeve_cuffs
from cast_d import SMILE, smooth_cheeks
from cast_e import add_cap, ball_cap, belt, crop, curls, mock_neck, tuck_in, white_glove
from desmond import beard
from garment import *
from outfit import *
from paint import *

__all__ = ["anjali_v2", "anjali_v2_b", "teuvo_v2", "teuvo_v2_b", "dot_v2"]

TAU = 2 * np.pi


def wave(x): return np.abs((x % 1) - .5) * 2    # 1 at whole numbers, 0 half way


def start(sp, cut, *more):
    h = body.Human(sp); h.bvh(); smooth_cheeks(h); h.bvh(); h.skull = hair.Skull(h); H = cut(h, sp["hair"], *more); return h, H, Dress(h)


def check(c, h1, lines, dark=.20, deep=.0009):
    """Seams: a dark line with a small groove."""
    for q in lines: c = c * (1 - dark * smooth(.0014, .0004, q))[..., None]; h1 = h1 - deep * smooth(.0016, .0004, q)
    return c, h1


def dressed(h, H, D, o, weave, over=None, sleeve=.40, hem_r=.080, shoe=None):
    """Shirt with a collar and tailored trousers; the shirt is tucked in, or has something over it."""
    J = h.J; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}; sh = J["l-shoulder"][1]; La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .012; hem = J["l-ankle"][1] + o.get("hem", .012); skin_ = (h.v[:13380], h.W[:13380]); parts = {}
    s, d = trousers(D, yw + .012, hem, .0090, .074, hem_r, slack=-.035); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0); pt = paint_trousers(h, col["trouser"], yw + .012, hem, 0, seam=col["seam"])
    Ls = La * sleeve; long = sleeve > .7; s1, rs, d1, f1 = shirt(D, (.060, .060), .016, .036, Ls, yw - .012, .0055, .062 if not long else .056, .062 if not long else .040, waist=.003, slack=-.035, frames=34); g2 = Garment(h, "top"); w1 = s1.M @ h.W
    lo = neck_loop(d1, s1.F, h); arms = [rs[l] for l in geo.boundary(s1.F) if abs(rs[l][:, 0].mean()) > .1]; yn = rs[lo][:, 1].min(); ends, yv, hv = [], 0, 0
    if over is None:
        d1 = tuck_in(h, d1, s1.F, yw + .010); r1, rr = seal(s1, rs, d1, .012, .0035); g2.add(r1.v, r1.F, r1.M @ h.W, rr, panel=top_panels(h, r1, rr), id=0)
        bv, bf = belt(h, g, yw + .008, skin_); D.parts.append(Part("gold", bv, bf, [np.zeros((len(q), 2)) + .5 for q in bf], nearest_w(bv, *skin_), {}, dict(color=np.ones((8, 8, 3)) * rgb("d8b25a"), rough=.25, metal=.9)))
    else:
        hv = D.hip - over["long"]; fv = lambda v, aw: soft_min(deep_neck(h, v, over["deep"], .066, .012, .008), armhole_field(h, v, aw, -.002), v[:, 1] - hv)
        s2, rs2, d2 = layer(D, fv, hv, over["ease"], waist=.006, slack=-.02, over=(d1, s1.F), bend=.6, frames=26); d2 = outside(d2 + vnormals(d2, s2.F) * .002, d, s.F, .008, hv + .16)
        k2 = fv(rs, parts_of(h, s1)[0]); kp = [k2[q].min() < .030 for q in s1.F]; a = Sheet(s1.F, s1.M, rs).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp); r1, rr = seal(a, a.v, b.v, .010, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr, panel=top_panels(h, r1, rr), id=0)
        r2, rr2 = seal(s2, rs2, d2, .012, .0045); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.2); ends = [rs2[l] for l in geo.boundary(s2.F)]; yv = rs2[neck_loop(rs2, s2.F, h)][:, 1].min()
        if over.get("buttons"):
            bits = Bits(h); on = on_cloth(d2, s2.F); wv = s2.M @ h.W
            for k in range(4): p, n = on(.004, yv - .020 - k * (yv - .045 - hv) / 3.2); v, f = disc(p, n, .0080, .0040, 12); bits.add(v, f, nearest_w(v, d2, wv))
            D.parts.append(bits.part("horn", over["buttons"], .4, 0))
    collar(g2, d1[lo], (d1, s1.F), h, stand=.025, fall=.046, point=.022, gap=.012, lift=.005, splay=.6, open_=.25)
    if long: sleeve_cuffs(g2, h, s1, d1, .046, .0050, 4)

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; arm = (ta > .06) & (ax > J["l-shoulder"][0]); fr = N[..., 2] > 0; an = np.arctan2(x, z - J["spine-3"][2]) * .15
        c = weave(col, x, y, z, an, arm, ta) if over is None else o["under"](col, x, y, z, an, arm, ta); h1 = .00006 * np.sin((x + z) * 2300) * np.sin(y * 2300) + cloth_folds(P, .9); e = edge_dist(P, arms)
        c, h1 = check(c, h1, [np.where(ax > .12, np.abs(ta - .012), 1), np.where(~np.bool_(long), np.abs(e - .021), 1)])
        pl = fr & (y < yn + .02) & (y > yn - (.110 if over is None else .5)); bx = np.abs(ax - .015); c = c * (1 - .16 * smooth(.0014, .0004, np.where(pl, bx, 1)))[..., None]; b = np.where(pl, np.hypot(x, (y - yn + .018) % .036 - .018), 1); c = mix(c, col["button"], smooth(.0050, .0042, b)); h1 = h1 + .0010 * smooth(.0050, .0036, b)
        if over is not None:
            w = weave(col, x, y, z, an, arm, ta); hw = cloth_folds(P, .7) + over["knit"](P); ed = edge_dist(P, ends); w = mix(w, col["trim"], smooth(over["rim"] + .0006, over["rim"] - .0006, ed)); hw = hw + .0006 * smooth(over["rim"] + .001, over["rim"] - .001, ed)
            if over.get("buttons"): w, hw = check(w, hw, [np.where(fr & (y < yv + .004), np.abs(x + .013), 1), np.where(fr, np.abs(np.maximum(np.abs(y - hv - .062) - .034, np.abs(ax - .085) - .040)), 1)], .35)
            c = np.where((i == 1)[..., None], w, c); h1 = np.where(i == 1, hw, h1)
        d_, ed = P[..., 0], P[..., 1] - 5; cc = mix(np.broadcast_to(col["collar"], P.shape), col["edge"], .9 * smooth(.0016, .0008, np.abs(np.minimum(ed, d_ + .002) - .0075))); c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, 0, h1)
        cu = np.broadcast_to(col["collar"], P.shape) * (1 - .14 * smooth(.05, .02, np.abs(P[..., 1] + .18)))[..., None]; c = np.where((i == 4)[..., None], cu, c); return c * (1 + .05 * fbm(P * 9, 3, 6))[..., None], np.where(i == 4, 0, h1)

    def paint_low(P, N, i, A):
        c, h1 = pt(P, N, i, A); b = np.broadcast_to(col["belt"], P.shape) * (1 + .06 * noise(P * 300, 2))[..., None]; return np.where((i == 2)[..., None], b, c), np.where(i == 2, 0, h1)
    D.hide(f1(h.v, D.base_w(*ARM)), .016, arms=True); D.thin = dict(glove=.5, shoes=.55, top=.60, bottom=.55, hat=.85); D.mats = dict(bottom=dict(rough=.72), top=dict(rough=.76), hat=dict(rough=.85))
    return dict(top=(g2, paint_top, 1024), bottom=(g, paint_low, 1024), shoes=shoe(D, col)), col


# ---------------------------------------------------------------- Anjali Raghunandan

ANJALI = dict(
    macro=dict(gender=0, age=.56, muscle=.62, weight=.42, height=.84, proportions=.72, cup=.38, firm=.8, race={"caucasian": .62, "asian": .22, "african": .16}),
    detail={"head-oval": .55, "head-scale-vert-incr": .15, "eye-scale-incr": .75, "eye-corner2-up": .30, "eye-height2-incr": .15, "eye-bag-decr": .5, "nose-scale-vert-incr": .20, "nose-hump-incr": .15, "nose-width2-decr": .10, "nose-point-width-decr": .15,
            "mouth-scale-horiz-incr": .25, "mouth-angles-up": .35, "mouth-lowerlip-volume-incr": .25, "mouth-upperlip-volume-incr": .15, "cheek-bones-incr": .70, "chin-prominent-incr": .25, "chin-width-decr": .20, "chin-height-incr": .10,
            "neck-scale-vert-incr": .25, "measure-shoulder-dist-incr": .30, "measure-waist-circ-decr": .25, "stomach-tone-incr": .6},
    style=dict(head=1.17, eye=1.28, hand=1.02, foot=1.05, eye_open=-.02),
    mood={"mouthSmileLeft": .40, "mouthSmileRight": .30, "browOuterUpRight": .30, "browOuterUpLeft": .12, "cheekSquintLeft": .15, "cheekSquintRight": .12},
    seed=71, scale=.94,
    look=dict(tone="a9693f", light="c58a5b", warm="85492b", blush="b0553e", blush_k=.30, nose_k=.15, lip="9a4a44", lip_k=.75, liner_k=.95, liner=.0026, shadow="6c412c", shadow_k=.40,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.22, **SMILE, iris=.64, pupil=.42, eye=("160a06", "47260f", "8f5a2c"), scalp="1c1210", scalp_k=.9,
              brow=dict(pts=[(.14, .30, .066), (.40, .42, .076), (.68, .44, .058), (.96, .28, .016)], col="1a0f0c", n=640, hair=8, lift=.003), lash=.85, lash_spikes=(8, 1), lash_base=.6),
    hair=dict(col=("0a0607", "1f1413", "4a322b"), curl=.15, contrast=.6, root=.15, tip=.12, sheen=.45, rough=.42, seed=37, size=512, round=.7),
)


def face_out(H):
    """Turns the faces of a combed shell outwards where its paths cross."""
    V, C = np.concatenate(H.V), np.concatenate(H.C)
    for q, f in enumerate(H.F):
        a, b, c, d = (V[i] for i in f)
        if np.cross(c - a, d - b) @ ((a + c) / 2 - C[f[0]]) < 0: H.F[q], H.U[q] = f[::-1], H.U[q][::-1]


def plait(h, look):
    """Combed back to the nape, then one long plait down the back on four bones."""
    H = hair.Hair(h); sk = H.sk; r = H.rng; ln = hair.line(hair.HAIRLINE_F); tie = (180, -12); D = lambda a, e: hair.direction(np.float64(a), np.float64(e))
    H.cap(ln, tie, cols=96, rows=14, lift=.008, ridge=.0028, k=31, stop=.97); face_out(H); T = sk.at(D(*tie)[None], .016)[0]; b = h.bvh(); y0 = T[1]; L = look.get("long", .46)

    def back(y):
        q = b.ray_cast((0., float(y), -1.0), (0, 0, 1))[0]; return -.05 if q is None else q[2]
    ys = np.linspace(0, 1, 17); zs = nd.gaussian_filter1d(np.minimum.accumulate([min(back(y0 - L * t), T[2] + .02) for t in ys]), 1.4, mode="nearest")
    mid = np.stack([0 * ys, y0 - L * ys, np.minimum(zs - .016 - .014 * smooth(0, .2, ys), T[2] + .006 - .014 * smooth(0, .2, ys))], 1); bones = hair.chain(h, mid, 4); at = lambda t: np.stack([np.interp(t, ys, mid[:, k]) for k in range(3)], 1)
    m = 66; t = np.linspace(-.05, .90, m); size = 1.10 - .42 * np.clip(t, 0, 1); grow = smooth(-.05, .04, t); root = np.maximum(-t, 0)[:, None] * [0, .30, .75]
    for k in range(3):
        a = TAU * (t * 4.6 + k / 3); P = at(np.clip(t, 0, 1)) + root + np.stack([.0150 * size * grow * np.sin(a), 0 * a, .0095 * size * grow * np.sin(2 * a)], 1); R = .0142 * size * (.72 + .28 * grow) * (1 + .10 * np.cos(2 * a)); round_lock(H, P, R, bones(np.clip(t, 0, 1)), 8)
    for i in range(9):    # the tail under the band
        q = np.linspace(.885, 1.0 + r.uniform(-.02, .03), 7); u = np.linspace(0, 1, 7); a = TAU * i / 9; P = at(np.clip(q, 0, 1)) + np.stack([np.cos(a) * (.004 + .013 * np.sin(np.pi * u * .8)), -L * np.maximum(q - 1, 0), np.sin(a) * (.004 + .009 * np.sin(np.pi * u * .8))], 1)
        round_lock(H, P, .0062 * (1 - .75 * smooth(.45, 1, u)), bones(np.clip(q, 0, 1)), 5)
    rings = [(-.0085, .0102), (-.0065, .0142), (0, .0152), (.0065, .0142), (.0085, .0102)]; c = at(np.array([.89]))[0]; a = np.arange(14) * TAU / 14; V = np.concatenate([c + np.stack([np.cos(a) * R, 0 * a - y, np.sin(a) * R * .9], 1) for y, R in rings]); H.band = (V, flip_out(V, geo.grid(5, 14, True), c), np.repeat(bones(np.array([.89])), len(V), 0))
    for g, az, el, l in ((1, 70, 8, .045), (-1, 71, 8, .040)):
        H.scalp_lock(g * az, el, l, .011, lambda d, t, g=g: np.array([g * (.12 - .5 * t), -1, .05 - .4 * t]), n=8, lift=(.001, .003, .003, .003), thick=.2, prof=lambda t: smooth(-.4, .25, t) * (1 - .95 * smooth(.3, 1.0, t)))
    return H


def spans(col, x, y, z, an, arm, ta):
    """A bold woven cloth: rows of stepped arches, each row between two stripes."""
    u = np.where(arm, z * 1.0, an) / .052; v = (np.where(arm, ta, y) / .078) % 1; st = lambda q, n: np.round(q * n) / n; k = np.floor(np.where(arm, ta, y) / .078) % 2; w = wave(u + .5 * k); arch = st(1 - w ** 1.6, 6) * .62 + .10
    c = np.broadcast_to(col["cloth"], x.shape + (3,)).copy(); c = np.where(((v < arch) & (v > .10))[..., None], col["dark"], c); c = np.where(((v < arch - .20) & (v > .10))[..., None], col["light"], c); c = np.where(((v > .84) & (v < .93))[..., None], col["light"], c); c = np.where((v < .045)[..., None], col["dark"], c)
    return c * (1 + .07 * np.sign(np.sin(u * 62)) * np.sign(np.sin(v * 78)))[..., None]


def plain(col, x, y, z, an, arm, ta): return np.broadcast_to(col["shirt"], x.shape + (3,)).copy()


ANJALI_LOOKS = {
    "woven": dict(cloth="e28e22", dark="2a2450", light="f8ecd2", collar="2a2450", edge="e28e22", button="f8ecd2", trouser="2b2a47", seam="484672", belt="e28e22", shoe=("f7f4ec", "e28e22", "2a2450"), sole=(.96, .95, .92), band="e28e22", glove="e28e22"),
    "sunday": dict(cloth="22807a", dark="12474d", light="f3d9a0", trim="f4efe2", shirt="f6f2e8", under=plain, collar="f6f2e8", edge="d8d0bd", button="e6ddc8", trouser="ece4d0", seam="cbbfa3", belt="22807a", shoe=("f7f4ec", "22807a", "c4643a"), sole=(.96, .95, .92), band="f3d9a0", glove="22807a"),
}


def trainers(o):
    return lambda D, col: footwear(D, "low", sock=(-.005, .035), sole=.026, wide=.009, laces=5, size=512, paint=golf_shoe(*(rgb(q) for q in o["shoe"]), rgb("f4f1ea"), sole=o["sole"]), rough=.5)


def anjali_v2(kind="woven"):
    o = ANJALI_LOOKS[kind]; h, H, D = start(ANJALI, plait); rib = lambda P: .0007 * np.sin(np.arctan2(P[..., 0], P[..., 2]) * 210) * np.sin(P[..., 1] * 900)
    cloth, col = dressed(h, H, D, o, spans, None if kind == "woven" else dict(long=.035, deep=.170, ease=.011, rim=.017, knit=rib), sleeve=.44 if kind == "woven" else .88, hem_r=.078, shoe=trainers(o))
    g = Garment(h, "band"); v, f, w = H.band; g.add(v, f, w, id=0); hair_pad(H, h); cloth.update(band=(g, lambda P, N, i, A: (np.broadcast_to(col["band"], P.shape) * 1.0, .0008 * np.sin(P[..., 1] * 1600)), 128), glove=white_glove(D, col["glove"])); return h, D, H, cloth


def anjali_v2_b(): return anjali_v2("sunday")


# ---------------------------------------------------------------- Teuvo Lumikko

TEUVO = dict(
    macro=dict(gender=1, age=.73, muscle=.72, weight=.82, height=.52, proportions=.30, race={"caucasian": 1.0}),
    detail={"head-square": .70, "head-fat-incr": .15, "eye-scale-incr": .25, "eye-corner2-down": .25, "eye-height2-decr": .15, "eye-bag-incr": .25, "eye-trans-in": .05, "nose-scale-horiz-incr": .20, "nose-volume-incr": .30, "nose-point-width-incr": .25, "nose-scale-vert-decr": .05,
            "mouth-scale-horiz-decr": .05, "cheek-bones-incr": .55, "cheek-volume-incr": .15, "chin-width-incr": .50, "chin-bones-incr": .35, "ear-scale-incr": .25, "neck-scale-horiz-incr": .45, "neck-scale-vert-decr": .30,
            "measure-shoulder-dist-incr": .55, "measure-waist-circ-incr": .25, "stomach-tone-incr": .3},
    style=dict(head=1.17, eye=1.16, hand=1.06, foot=1.10, eye_open=-.05),
    mood={"browDownLeft": .10, "browDownRight": .10, "mouthSmileLeft": .10, "mouthSmileRight": .10, "eyeSquintLeft": .22, "eyeSquintRight": .22},
    seed=83,
    look=dict(tone="e6b699", light="f3cdb3", warm="c77b60", blush="d8614c", blush_k=.62, nose_k=.55, lip="b9736a", lip_k=.45, liner_k=.35, liner=.0012, shadow="b0806c", shadow_k=.30,
              src="middleage_caucasian_male/middleage_lightskinned_male_diffuse.png", detail=.36, **SMILE, iris=.60, pupil=.40, eye=("25404f", "7aa4b8", "d3e6ea"), scalp="c9b08a", scalp_k=.6,
              brow=dict(pts=[(.14, .24, .070), (.40, .30, .084), (.68, .30, .070), (.96, .16, .024)], col="d9c49a", n=620, hair=9, lift=.004), lash=.35, lash_spikes=(6, 0), lash_base=.4),
    hair=dict(col=("b89d6e", "e6d4ac", "faf1dc"), curl=.20, contrast=.5, root=.14, tip=.15, sheen=.20, rough=.75, seed=41, size=512, round=.6),
)


def knit_cap(h, y_front, y_back, clear=.010, fold=.052, high=.030):
    """A knitted cap with its edge folded up. ids: 0 crown, 1 fold."""
    sk = h.skull; n = 72; a = np.arange(n) * 360 / n - 180; foot = y_back + (y_front - y_back) * (.5 + .5 * np.cos(np.radians(a))); R = head_ring(sk, a, foot + .012, clear); mid = np.array([0, 0, sk.C[2]]); o = (R - mid) * [1, 0, 1]; r0 = np.linalg.norm(o, axis=1, keepdims=True); o /= r0; r0 = nd.gaussian_filter1d(r0, 2, axis=0, mode="wrap"); up = np.array([0, 1.0, 0]); base = foot[:, None]; top = sk.top + high; V = []
    for u in (.10, .25, .40, .54, .67, .78, .87, .94, .98): V.append(mid + o * r0 * (1 - u ** 2.6) ** (1 / 2.3) * (1 + .02 * np.sin(np.pi * u)) + up * (base + (top - base) * u))
    V = np.concatenate(V + [[mid + [0, top, 0]]]); m = len(V) - 1; F = geo.grid(9, n, True) + [[m - n + j, m - n + (j + 1) % n, m] for j in range(n)]; F = flip_out(V, F, sk.C); rows = []
    for y, q in ((.006, -.005), (.001, -.001), (.000, .004), (.005, .0085), (fold * .5, .0105), (fold - .005, .0090), (fold, .0050), (fold - .002, .0), (fold - .008, -.006)): rows.append(mid + o * (r0 + q - .10 * max(y - .02, 0)) + up * (base + y))
    B = np.concatenate(rows); G = geo.grid(9, n, True); f = G[4 * n]; G = G if np.cross(B[f[1]] - B[f[0]], B[f[2]] - B[f[0]]) @ (B[f[0]] - sk.C) > 0 else [q[::-1] for q in G]; return [(V, F, 0), (B, G, 1)], foot


def knit_paint(h, main, fold):
    C = h.skull.C

    def f(P, N, i, A):
        an = np.arctan2(P[..., 0], P[..., 2] - C[2]); y = P[..., 1]; rib = np.sin(an * 34); q = np.where(i == 1, rib, np.sin(an * 34)); st = np.sin(y * 760 + 1.4 * np.abs(rib)); c = np.where((i == 1)[..., None], fold, main) * (1 + .13 * np.sign(q) * np.abs(q) ** .6 + .05 * st)[..., None]; return c, .0013 * np.sqrt(np.abs(q)) * np.sign(q) + .0003 * st
    return f


def gather(h, v, F, end, air=.0055, high=.085):
    """A sleeve pushed up the arm: its end closes round the forearm, and the cloth above bunches a little."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(h.v[:13380].tolist(), h.bodyF); ta, far = h.arm(v); k = smooth(end - high, end - .030, ta) * (far < .12); v = v.copy()
    for i in np.where((k > 0) & (np.abs(v[:, 0]) > .15))[0]:
        p, n, _, _ = t.find_nearest(v[i].tolist()); p, n = np.array(p), np.array(n); v[i] += (p + n * air - v[i]) * k[i]
    return v + vnormals(v, F) * (.0035 * np.sin((end - ta) * 190) * smooth(end - .16, end - .06, ta) * smooth(end - .025, end - .05, ta) * (far < .12))[:, None]


TEUVO_LOOKS = {
    "jumper": dict(wool="486c8e", dark="35506d", band="e9e1cf", trouser="4a453f", seam="2f2b27", cap="c8553a", fold="b0452d", shoe=("5d4631", "3c2c1f", "2a1f17"), sole=(.86, .82, .74), sock="e9e1cf", glove="486c8e", sleeve=.79),
    "summer": dict(wool="963a30", dark="742a23", band="eddcbb", trouser="b3a68a", seam="8c8069", cap="e5cf9e", fold="d3ba84", shoe=("8a6a48", "5b4430", "3a2b1f"), sole=(.90, .86, .78), sock="eddcbb", glove="963a30", sleeve=.46),
}


def teuvo_v2(kind="jumper"):
    o = TEUVO_LOOKS[kind]; ye = 0; h, H, D = start(TEUVO, lambda h, k: crop(h, k, hair.line(hair.HAIRLINE_M), None)); J = h.J; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}
    La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .010; hem = J["l-ankle"][1] + .004; hv = D.hip - .030; sh = J["l-shoulder"][1]; Ls = La * o["sleeve"] - (.012 if o["sleeve"] > .9 else 0); long = o["sleeve"] > .7
    s, d = trousers(D, yw + .02, hem, .0100, .088, .098, slack=-.03); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0); pt = paint_trousers(h, col["trouser"], yw + .02, hem, 0, seam=col["seam"], crease=False)
    s1, rs, d1, f1 = shirt(D, (.068, .066), .018, .026, Ls, hv, .0125, .070 if long else .076, .041 if long else .074, waist=.006, slack=-.02, frames=32, bend=.9); d1 = outside(d1 + vnormals(d1, s1.F) * .002, d, s.F, .009, hv + .18); d1 = gather(h, d1, s1.F, Ls) if long else d1; r1, rr = seal(s1, rs, d1, .014, .0060, None if long else .075); g2 = Garment(h, "top"); g2.add(r1.v, r1.F, r1.M @ h.W, rr, panel=top_panels(h, r1, rr), id=0)
    w1 = s1.M @ h.W; lo = neck_loop(d1, s1.F, h); arms = [rs[l] for l in geo.boundary(s1.F) if abs(rs[l][:, 0].mean()) > .1]; low = [rs[l] for l in geo.boundary(s1.F) if abs(rs[l][:, 0].mean()) < .1 and rs[l][:, 1].mean() < hv + .05]; rim = mock_neck(g2, h, d1[lo], (d1, w1), high=.036, ease=.0135, front=.45, give=.045)

    def paint_t(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; arm = (ta > .06) & (ax > J["l-shoulder"][0]) & ((y > sh - .20) | (ax > .27)); an = np.where(arm, z, np.arctan2(x, z - J["spine-3"][2]) * .17); L = np.where(arm, ta, sh - y)
        v = np.abs(((an / .0105) % 1) - .5) * 2; st = np.sin((np.where(arm, ta, y) + .0045 * v) * 760); c = np.broadcast_to(col["wool"], P.shape) * (1 + .07 * st * (.4 + .6 * v) - .10 * smooth(.75, 1, v) + .06 * fbm(P * 12, 3, 5))[..., None]; hk = .0008 * st * (1 - .6 * v) - .0006 * smooth(.7, 1, v) + cloth_folds(P, 1.3)
        # two cables down the chest and one down each sleeve
        cab = np.where(arm, z - J["l-shoulder"][2], ax - .062); tw = .0095 * np.sin(np.where(arm, ta, y) * 110); rope = np.maximum(smooth(.0105, .002, np.abs(cab - tw)), smooth(.0105, .002, np.abs(cab + tw))); side = smooth(.0034, .0008, np.abs(np.abs(cab) - .0245)); hk = hk + (.0042 * rope + .0016 * side) * np.where(arm & long, smooth(.42, .30, ta), 1); c = c * (1 + .13 * rope - .20 * smooth(.3, 0, rope) * smooth(.024, .020, np.abs(cab)))[..., None]
        bd = np.maximum(smooth(.0115, .0105, np.abs(L - .155)), smooth(.0045, .0036, np.abs(np.abs(L - .155) - .019))) * (1 if long else ~arm); c = mix(c, col["band"] * (1 + .08 * st)[..., None], bd); rb = np.maximum(smooth(.046, .044, edge_dist(P, low)), smooth(.051, .049, edge_dist(P, arms)) if long else smooth(.031, .029, edge_dist(P, arms))); q = np.sin(an * 620); c = mix(c, col["dark"] * (1 + .12 * q)[..., None], rb); hk = hk * (1 - rb) + .0012 * q * rb
        c, hk = check(c, hk, [np.where(ax > .12, np.abs(ta - .008), 1)], .15); e = np.arctan2(x, z - J["neck"][2]); q = np.sin(e * 96); c = np.where((i == 2)[..., None], col["dark"] * (1 + .14 * q)[..., None], c); hk = np.where(i == 2, .0011 * q, hk); return c, hk
    D.hide(f1(h.v, D.base_w(*ARM)), .020, arms=True); near = np.linalg.norm((h.v - J["neck"]) * [1, 0, 1], axis=1) < .13; D.hide(np.where(near & (h.v[:, 1] > sh - .05), rim(h.v) - h.v[:, 1], -1), .005, head=True); a, b, c = (rgb(q) for q in o["shoe"]); shoes = footwear(D, "low", sock=(-.005, .06), sole=.026, wide=.010, laces=5, size=512, paint=golf_shoe(a, b, c, col["sock"], sole=o["sole"]), rough=.62)
    pc, _ = knit_cap(h, J["l-eye"][1] + .050, J["l-eye"][1] - .004); D.thin = dict(glove=.5, shoes=.55, top=.55, bottom=.60, hat=.8); D.mats = dict(top=dict(rough=.92), hat=dict(rough=.95), bottom=dict(rough=.85)); hs = dict(TEUVO["hair"], size=256); h.extra = [lambda h, D: [beard(h, hs), hair.moustache(h, hs)]]; hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 1024), bottom=(g, pt, 1024), glove=white_glove(D, col["glove"]), shoes=shoes, hat=add_cap(h, pc, knit_paint(h, col["cap"], col["fold"]), 512))


def teuvo_v2_b(): return teuvo_v2("summer")


# ---------------------------------------------------------------- Dot, who minds sheep

DOT = dict(
    macro=dict(gender=0, age=.64, muscle=.66, weight=.48, height=.42, proportions=.55, cup=.42, firm=.7, race={"caucasian": 1.0}),
    detail={"head-oval": .30, "head-square": .25, "eye-scale-incr": .45, "eye-height2-incr": .15, "eye-bag-decr": .4, "nose-point-up": .15, "nose-scale-vert-incr": .10, "nose-point-width-incr": .15, "mouth-scale-horiz-incr": .20, "mouth-angles-up": .30,
            "cheek-volume-decr": .15, "cheek-bones-incr": .75, "chin-prominent-incr": .30, "chin-height-incr": .25, "chin-width-incr": .10, "ear-scale-incr": .15, "measure-shoulder-dist-incr": .2},
    style=dict(head=1.15, eye=1.20, hand=1.04, foot=1.10, eye_open=.0),
    mood={"mouthSmileLeft": .40, "mouthSmileRight": .46, "browInnerUp": .12, "browOuterUpLeft": .15, "browOuterUpRight": .15, "cheekSquintLeft": .2, "cheekSquintRight": .2},
    seed=97, cap_clear=.0110,
    look=dict(tone="eabb9d", light="f7d3ba", warm="cc8061", blush="dd6450", blush_k=.50, nose_k=.35, lip="c26a62", lip_k=.60, liner_k=.55, liner=.0016, shadow="b88570", shadow_k=.30,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.22, freckles=.85, **SMILE, iris=.63, pupil=.42, eye=("20301f", "5f7f4e", "b5c98a"), scalp="5b2c17", scalp_k=.8,
              brow=dict(pts=[(.18, .32, .044), (.42, .43, .052), (.68, .43, .040), (.90, .30, .012)], col="7a3d1f", n=480, hair=7, lift=.003), lash=.6, lash_spikes=(8, 0), lash_base=.5),
    hair=dict(col=("4a1f0e", "9c4a20", "dd8a48"), curl=.55, contrast=.6, root=.22, tip=.25, sheen=.30, rough=.6, seed=43, round=.6, size=512, n=230),
)


def wax(col, x, y, z, an, arm, ta):
    """A waxed waistcoat, worn pale where it rubs."""
    P = np.stack([x, y, z], -1); return np.broadcast_to(col["coat"], P.shape) * (1 + .16 * fbm(P * 14, 4, 3) + .06 * noise(P * 200, 4))[..., None]


def squares(col, x, y, z, an, arm, ta):
    u, v = np.where(arm, z, an) / .030, np.where(arm, ta, y) / .030; a, b = smooth(.46, .54, wave(u)), smooth(.46, .54, wave(v)); c = mix(np.broadcast_to(col["shirt"], x.shape + (3,)), col["square"], .50 * a + .50 * b); return mix(c, col["line"], .6 * np.maximum(smooth(.06, .03, wave(u)), smooth(.06, .03, wave(v))))


def tweed(h, main, other, button):
    C = h.skull.C

    def f(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; an = np.arctan2(x, z - C[2]); r = np.hypot(x, z - C[2]); u = np.where(i == 0, an * .11, x); v = np.where(i == 0, y - r * .6, z); zig = np.sin((u + .0032 * (wave(v / .011) * 2 - 1)) * 900); c = mix(np.broadcast_to(main, P.shape), other, .5 + .35 * zig) * (1 + .12 * noise(P * 420, 3))[..., None]; c = np.where((i == 2)[..., None], main * .6, c)
        s = np.where(i == 0, np.abs(((np.degrees(an) + 22.5) % 45) - 22.5) * np.pi / 180 * r, 1); c, h1 = check(c, .0005 * zig, [s], .28); return np.where((i == 3)[..., None], button, c), h1
    return f


def dot_v2():
    o = dict(shirt="f2e8d2", square="b5513a", line="35506d", coat="5a6140", trim="3e432b", collar="f2e8d2", edge="b5513a", button="e6d6b4", trouser="8a6d49", seam="66502f", belt="4a3524", under=squares, hem=.030)
    sp = DOT; eye = body.Human(sp).J["l-eye"][1]; at = eye + .062, eye + .006; h, H, D = start(sp, curls, hair.line(hair.HAIRLINE_F), at)
    boots = lambda D, col: footwear(D, "boot", sock=(-.005, .03), sole=.024, wide=.008, laces=6, size=512, paint=golf_shoe(rgb("6b4a30"), rgb("54391f"), rgb("2e2016"), rgb("cfc4a8"), sole=(.45, .38, .30), saddle=False), rough=.55)
    cloth, col = dressed(h, H, D, o, wax, dict(long=.030, deep=.150, ease=.013, rim=.0085, knit=lambda P: .0005 * fbm(P * 60, 3, 2), buttons="d9c49a"), sleeve=.90, hem_r=.070, shoe=boots)
    cp, foot = ball_cap(h, *at, clear=sp["cap_clear"], high=.012, reach=.052, wide=50, curve=.016); cloth["hat"] = add_cap(h, cp, tweed(h, rgb("7b6a4c"), rgb("3f4636"), rgb("7b6a4c")), 512); hair_pad(H, h); return h, D, H, cloth
