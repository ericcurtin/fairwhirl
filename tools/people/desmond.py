# SPDX-License-Identifier: Apache-2.0
"""Desmond, his beard and his scarf: who he is and how he is built."""
import numpy as np
from scipy import ndimage as nd
import body, geo, hair, skin
from cast import cloth_folds, deep_neck, golf_shoe, hair_pad, leg_panels, paint_trousers, rod, trousers
from cast_b import Bits, layer, on_cloth, sleeve_cuffs
from garment import *
from outfit import *
from paint import *

TAU = 2 * np.pi

MANE = [(0, 46), (16, 49), (32, 50), (46, 38), (58, 24), (70, 4), (78, -10), (85, -2), (92, 8), (106, 6), (118, -9), (135, -30), (180, -42)]
# where the beard begins, from the chin to the ear
CHIN = [(0, -41), (12, -40), (22, -35), (34, -28), (50, -22), (64, -13), (74, -2), (82, 8), (100, 10)]
DESMOND = dict(
    macro=dict(gender=1, age=.72, muscle=.55, weight=1.0, height=.84, proportions=.35, race={"african": 1.0}),
    detail={"head-rectangular": .35, "head-round": .2, "head-fat-incr": .25, "head-scale-vert-incr": .2, "eye-scale-incr": .6, "eye-corner2-down": .2, "eye-bag-incr": .3, "nose-scale-horiz-incr": .25, "nose-volume-incr": .3,
            "nose-scale-vert-incr": .1, "mouth-scale-horiz-incr": .35, "mouth-angles-up": .4, "mouth-lowerlip-volume-incr": .2, "cheek-bones-incr": .7, "cheek-volume-incr": .3, "chin-width-incr": .3, "chin-prominent-incr": .3,
            "neck-scale-horiz-incr": .3, "neck-scale-vert-decr": .1, "stomach-pregnant-incr": .75, "measure-shoulder-dist-incr": .5, "measure-waist-circ-incr": .9, "measure-hips-circ-incr": .5, "measure-bust-circ-incr": .4},
    style=dict(head=1.14, eye=1.28, hand=1.14, foot=1.08, eye_open=-.03),
    mood={"mouthSmileLeft": .60, "mouthSmileRight": .60, "browInnerUp": .3, "browOuterUpLeft": .35, "browOuterUpRight": .35, "eyeSquintLeft": .15, "eyeSquintRight": .15},
    seed=44, scale=.895,
    look=dict(tone="6e432b", light="8d5a3b", warm="54301e", blush="8c3f2e", blush_k=.35, nose_k=.2, lip="7e4038", lip_k=.55, liner_k=.6, liner=.0015, shadow="4e2d1e", shadow_k=.35,
              src="middleage_african_male/middleage_darkskinned_male_diffuse.png", detail=.35, iris=.64, pupil=.42, eye=("1a0c06", "54301a", "a3703a"),
              brow=dict(pts=[(.15, .27, .066), (.42, .38, .082), (.68, .38, .068), (.94, .21, .024)], col="aaa59e", n=640, hair=9, lift=.004),
              lash=.4, lash_spikes=(6, 0), lash_base=.5, hairline=MANE, scalp="4a3a32", scalp_k=.8, rough=.58),
    hair=dict(col=("4a4642", "9d9891", "dedad2"), curl=.25, contrast=.6, root=.18, tip=.25, sheen=.25, rough=.7, seed=19, size=512, round=.6),
)


def mane(h, look):
    """Silver waves combed back from the brow, full behind the ears, down to the collar."""
    H = hair.Hair(h); r = H.rng; ln = hair.line(MANE); D = lambda a, e: hair.direction(np.float64(a), np.float64(e)); C = D(180, 18)
    H.cap(ln, (180, 22), cols=72, rows=9, lift=.010, ridge=.002, k=17, wave=.3)
    slim = lambda t: smooth(-.6, .2, t) * (1 - .85 * smooth(.6, 1.03, t))
    for x, cnt, L, w, lf in ((.16, 12, .085, .034, .016), (.34, 18, .100, .034, .018), (.54, 24, .110, .033, .020), (.76, 30, .115, .031, .019), (.98, 34, .110, .028, .015)):
        for i in range(cnt):
            az = (i + r.uniform(-.25, .25) + .5) / cnt * 360 - 180; R = D(az, float(ln(az)) + 2); d = hair.slerp(C, R, x); a, e = hair.angles(d); low = smooth(95, 140, abs(az)) * smooth(.6, .95, x); wob = r.uniform(-.25, .25)

            def flow(d, t, low=low, wob=wob):
                f = d * (C @ d) - C if low > .5 else C - d * (C @ d); f = f / max(np.linalg.norm(f), 1e-6)
                return (f * [1, .1, 1] + [0, -1.2, 0] if low > .5 else f + [0, -.35 * t, 0]) + np.cross(d, f) * (.30 * np.sin(4.5 * t + 6 * wob) + wob * .5)
            H.scalp_lock(float(a), float(e), L * r.uniform(.85, 1.12) * (1 - .45 * low), w * r.uniform(.9, 1.15), flow, n=8, seg=3, lift=(.004, lf, lf * .95, lf * .55), thick=.24, roll=r.uniform(-.15, .15), prof=slim)
    return H


def beard(h, look):
    """A full round beard on the jaw, with a moustache. Follows the face morphs."""
    H = hair.Hair(h); sk, r = H.sk, H.rng; ed = hair.line(CHIN); b = h.bvh()

    def jaw(d, off):
        """The skin seen from outside, chin included."""
        out = []; far = np.interp(np.abs(hair.angles(d)[0]), [0, 30, 50, 60, 70, 80, 90], [.212, .192, .174, .166, .152, .138, .130])
        for q, m in zip(d, far):
            t = b.ray_cast((sk.C + q * .4).tolist(), (-q).tolist())[0]; R = m if t is None else np.linalg.norm(np.array(t) - sk.C); out.append(sk.C + q * min(R, m))
        return np.array(out) + d * np.asarray(off)[:, None]

    def at(az, t, off):
        """t 0 is the upper edge, 1 the lower rim, which hangs free below the chin."""
        az = np.asarray(az, float); e0 = ed(az); el = e0 + (-34 - 20 * np.exp(-(az / 50) ** 2) - e0) * np.minimum(t, 1) ** .9; f = np.exp(-(az / 42) ** 2); full = smooth(0, .45, t) * (.35 + .65 * f)
        p = jaw(hair.direction(az, el), off + .020 * full); return p + np.stack([0 * az, -(.004 + .015 * f) * smooth(.35, 1.1, t), .007 * f * smooth(.3, .9, t)], -1)
    n = 61; az = np.linspace(-84, 84, n); rows = np.linspace(0, 1, 9); V = np.concatenate([at(az, np.full(n, t), .0005 + .004 * smooth(0, .15, t)) for t in rows])
    # the underside, tucked back to the throat
    rim = V[-n:]; el = -54 + 20 * (1 - np.exp(-(az / 50) ** 2)) - 6 - 12 * np.exp(-(az / 42) ** 2); back = jaw(hair.direction(az * .94, el), np.full(n, -.004)); V = np.concatenate([V] + [rim + (back - rim) * q - [0, .006 * np.sin(np.pi * q), 0] for q in (.3, .65, 1)])
    m = 12; g = geo.grid(m, n); f = g[4 * (n - 1) + 30]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]])[2] < 0: g = [q[::-1] for q in g]
    u = np.abs(((np.arange(n) / (n - 1) * 5) % 2) - 1) * H.CAP * .96 + .008; U = np.stack([np.tile(u, m), np.repeat(np.r_[.98 - .85 * rows, .2, .3, .4], n)], 1)
    H._add(V, g, [U[q] for q in g], H.head(len(V)))
    slim = lambda t: smooth(-.5, .2, t) * (1 - .85 * smooth(.6, 1.03, t))
    for t0, L, cnt, w, off in ((.52, .56, 25, .021, .004), (.28, .55, 29, .020, .007), (.0, .55, 33, .017, .006)):
        for i in range(cnt):
            a = -82 + 164 * (i + .5) / cnt + r.uniform(-1.5, 1.5); t = np.linspace(t0, t0 + L * r.uniform(.88, 1.12), 7); q = np.linspace(0, 1, 7); aa = a * (1 - .10 * q) + 3.5 * np.sin(q * 5 + i * 1.9)
            P = at(aa, t, off * (.25 + .75 * np.sin(np.pi * (.12 + .75 * q)))); N = P - (sk.C - [0, .05, .01]); N /= np.linalg.norm(N, axis=1, keepdims=True); H.lock(P, N, w * r.uniform(.85, 1.15), .28, None, seg=3, prof=slim)
    hair.pad_weights(H); p = H.part(dict(look, root=.1, seed=27), "beard", 512); i, w = h.bind(p.v, 6); p.morphs = skin.follow(h, i, w)
    return p


def scarf(D, on, d, W, loop, long=.30):
    """A silk scarf: two turns round the neck, a knot to one side, one end in front and one thrown over the shoulder. Returns pieces (v, F, w, paint space)."""
    h = D.h; n = 48; c = resample(loop, n); c = geo.relax_loop(c, 6) if hasattr(geo, "relax_loop") else c; ax = np.array([0, 0, h.J["neck"][2]]); o = c - ax; o[:, 1] = 0; rr = np.linalg.norm(o, axis=1, keepdims=True); o /= rr; a = np.arctan2(o[:, 0], o[:, 2]); out = []
    for y, r0, r1, ph in ((.004, .010, .017, 0), (.026, .004, .015, 2.0)):
        P = c + o * r0 + np.stack([0 * a, y + .006 * np.sin(a + ph) - .012 * np.exp(-(a / .7) ** 2), 0 * a], 1); up = np.array([0, 1.0, 0]); k = 9; b = np.arange(k) * 2 * np.pi / k
        w_ = r1 * (1 + .10 * np.sin(a * 5 + ph)); V = np.concatenate([P[i] + w_[i] * (np.cos(b)[:, None] * o[i] * .72 + np.sin(b)[:, None] * up * 1.05) for i in range(n)]); F = geo.grid(n, k, True) + [[(n - 1) * k + j, (n - 1) * k + (j + 1) % k, (j + 1) % k, j] for j in range(k)]
        f = F[0]; F = [q[::-1] for q in F] if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - P[0]) < 0 else F
        ft = np.stack([np.repeat(np.arange(n), k) / n * .42, np.tile(np.arange(k), n) / k * .10], 1); out.append((V, F, nearest_w(V, d, W), np.c_[ft, np.zeros(len(V))]))
    y0 = c[np.argmax(c[:, 2]), 1] - .010; m = 11; k = 7; s = np.linspace(0, 1, m)
    for g, x0, x1, L, back in ((1, .012, .062, long, False), (1, .078, .098, long * .78, True)):
        rows = []
        for t in s:
            w_ = .018 + .024 * smooth(0, .35, t) + .006 * t; row = []; top = y0 + (.045 if back else 0)
            for u in np.linspace(-1, 1, k):
                x = x0 + (x1 - x0) * t + u * w_; y = top - L * t + .004 * np.sin(u * 5); q, nn = (on[1] if back else on[0])(x, y); row.append(q + nn * (.009 + .0035 * np.sin(u * 6.5 + t * 3)) + [0, 0, 0])
            rows.append(np.array(row))
        for lay in (0, 1): pass
        T = np.concatenate(rows); mid = T.mean(0) - [0, 0, .2 * (-1 if back else 1)]; F = flip_out(T, geo.grid(m, k), mid); nr = vnormals(T, F); B = T - nr * .0035; V = np.concatenate([T, B]); N = m * k; F2 = F + [[i + N for i in q[::-1]] for q in F]
        for e in ([i * k for i in range(m)], [i * k + k - 1 for i in range(m)], list(range(k)), list(range(N - k, N))):
            for i, j in zip(e, e[1:]):
                q = [i, j, j + N, i + N]; z = np.cross(V[q[1]] - V[q[0]], V[q[2]] - V[q[0]]); F2.append(q if z @ (V[i] - T.mean(0)) > 0 else q[::-1])
        ft = np.stack([np.tile(np.linspace(-1, 1, k) * .045, m), np.repeat(s * L, k)], 1); ft = np.concatenate([ft, ft]); out.append((V, F2, nearest_w(V, d, W), np.c_[ft, np.ones(len(V))]))
    # the knot
    p, nn = on[0](.012, y0 + .004); t = np.linspace(0, np.pi, 9); b = np.arange(12) * np.pi / 6
    V = np.concatenate([p + nn * .016 + np.stack([.026 * np.sin(q) * np.cos(b), np.full(12, .021 * np.cos(q)), .019 * np.sin(q) * np.sin(b)], 1) for q in t]); F = flip_out(V, geo.grid(9, 12, True), V.mean(0)); ft = np.stack([np.tile(np.cos(b) * .03, 9), np.repeat(t * .02, 12)], 1)
    out.append((V, F, np.repeat(nearest_w(p[None], d, W), len(V), 0), np.c_[ft, np.zeros(len(V))])); return out


LOOKS = {
    "opening": dict(vest="6e1c48", dam="8f2f62", trim="d9aa4e", shirt="f6f1e4", scarf="e2b33c", dot="8f2338", pants="2b2a33", side="4a2440", shoe=("26222a", "6e1c48", "d9aa4e"), sock="6e1c48"),
    "matinee": dict(vest="efe3c8", dam="dcc79c", trim="2f7a74", shirt="cfe0ea", scarf="2f8f88", dot="f3e6c0", pants="a88f6c", side="8a7250", shoe=("f4eee0", "a06a3c", "5a3a22"), sock="2f8f88"),
}


def desmond_v2(kind="opening"):
    o = LOOKS[kind]; h = body.Human(DESMOND); h.bvh(); h.skull = hair.Skull(h); H = mane(h, DESMOND["hair"]); D = Dress(h); J = h.J; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}; gold = Bits(h)
    La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .01; sh = J["l-shoulder"][1]; hem = J["l-ankle"][1] - .010
    s, d = trousers(D, yw + .02, hem, .010, .092, .104, slack=-.03); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0); pt = paint_trousers(h, col["pants"], yw + .02, hem, 0)

    def paint_b(P, N, i, A):
        c, h1 = pt(P, N, i, A); L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); k = smooth(.0125, .0115, np.abs(P[..., 2] - L[..., 2] + .004)) * (np.abs(P[..., 0]) > np.abs(L[..., 0])); return mix(c, col["side"], k), h1 + .0005 * k
    # full stage sleeves, gathered at the wrist
    s1, rs1, d1, f1 = shirt(D, (.074, .072), .016, .050, La - .020, yw + .02, .007, .084, .046, slack=.0, bend=.35)
    hv = D.hip - .012; fv = lambda v, aw: soft_min(deep_neck(h, v, .215, .072, .012, .008), armhole_field(h, v, aw, -.004), v[:, 1] - hv - .030 * smooth(.0, .10, np.abs(v[:, 0])) + .03)
    s2, rs2, d2 = layer(D, fv, hv - .03, .014, waist=.012, slack=-.012, over=(d1, s1.F), bend=.8, frames=26); d2 = outside(d2 + vnormals(d2, s2.F) * .003, d, s.F, .008, hv + .14); g2 = Garment(h, "top")
    k2 = fv(rs1, parts_of(h, s1)[0]); kp = [k2[q].min() < .030 for q in s1.F]; a = Sheet(s1.F, s1.M, rs1).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp); r1, rr1 = seal(a, a.v, b.v, .010, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr1, panel=top_panels(h, r1, rr1), id=0)
    lo = neck_loop(d1, s1.F, h); sleeve_cuffs(g2, h, s1, d1, .042, .0055, 4)
    r2, rr2 = seal(s2, rs2, d2, .010, .0045); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.2)
    ve = [rs2[l] for l in geo.boundary(s2.F)]; ln = rs2[neck_loop(rs2, s2.F, h)]; yv = ln[:, 1].min(); w1, wv = s1.M @ h.W, s2.M @ h.W; on = on_cloth(d2, s2.F)
    for k in range(5): p, n = on(0, yv - .020 - k * (yv - .050 - hv) / 4.2); v, f = disc(p, n, .0085, .0045, 12); gold.add(v, f, nearest_w(v, d2, wv))
    cl = np.concatenate([d1, d2]); cw = np.concatenate([w1, wv]); cf = list(s1.F) + [[int(i) + len(d1) for i in f] for f in s2.F]; both = (on_cloth(cl, cf), on_cloth(cl, cf, False)); g3 = Garment(h, "scarf")
    for v, f, w, q in scarf(D, both, cl, cw, d1[lo]): g3.add(v, f, w, q, uv=[q[x][:, :2] for x in f], ft=f, id=0)

    def paint_s(P, N, i, A):
        x, y = P[..., 0], P[..., 1]; c = np.broadcast_to(col["scarf"], P.shape) * (1 + .10 * np.sin(x * 300 + 3 * np.sin(y * 40)))[..., None]; u, v = (x / .021 + .5 * (np.floor(y / .018) % 2)) % 1 - .5, (y / .018) % 1 - .5
        k = smooth(.27, .21, np.hypot(u, v * .86)); c = mix(c, col["dot"], k); t = P[..., 2] > .5; e = t * smooth(.018, .017, .30 - y) * (y > .1); return mix(c, col["dot"], e * .8), .0010 * np.sin(x * 260 + 2 * np.sin(y * 30))

    def paint_t(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); fr = N[..., 2] > 0
        c = np.broadcast_to(col["shirt"], P.shape).copy(); h1 = .00005 * np.sin((x + z) * 2600) * np.sin(y * 2600) + cloth_folds(P, 1.5); q = np.where(ax > .12, np.abs(A["arm"] - .012), 1); c = c * (1 - .16 * smooth(.0014, .0004, q))[..., None]; h1 = h1 - .0009 * smooth(.0015, .0004, q)
        # velvet, woven with a leaf pattern
        L = np.arctan2(x, z - J["spine-3"][2]) * .15; row = np.floor(y / .052); u, v = ((L / .046 + .5 * (row % 2)) % 1 - .5) * .046, ((y / .052) % 1 - .5) * .052; s = np.where(row % 2 > 0, .62, -.62)
        a, q = v * np.cos(s) + u * np.sin(s), np.abs(u * np.cos(s) - v * np.sin(s)); blade = q - .0092 * np.clip(1 - (a / .021) ** 2, 0, 1) * (1 - .30 * a / .021); rib = smooth(.0004, .0013, q); vein = np.abs(((a - .8 * q) / .0075) % 1 - .5) * .0075
        m = np.maximum(smooth(.0005, -.0005, blade) * rib * smooth(.0002, .0011, vein), smooth(.0013, .0006, q) * smooth(-.027, -.026, a) * smooth(-.019, -.020, a))
        w = mix(np.broadcast_to(col["vest"], P.shape) * (1 + .12 * fbm(P * 13, 3, 5))[..., None], col["dam"], .40 * m); hv1 = cloth_folds(P, .55) + .0004 * m
        ed = edge_dist(P, ve); w = mix(w, col["trim"], smooth(.0052, .0044, ed)); hv1 = hv1 + .0010 * smooth(.0055, .0040, ed); cut = np.where(fr & (y < yv + .004), np.abs(x + .013), 1); w = w * (1 - .4 * smooth(.0018, .0005, cut))[..., None]
        pk = np.where(fr, np.maximum(np.abs(y - hv - .070 - .15 * (ax - .1)) - .007, np.abs(ax - .100) - .036), 1); w = mix(w, col["trim"], smooth(.0008, -.0008, np.abs(pk) - .0008)); hv1 = hv1 + .0010 * smooth(.0008, -.0008, pk)
        c = np.where((i == 1)[..., None], w, c); h1 = np.where(i == 1, hv1, h1); cu = np.broadcast_to(col["shirt"], P.shape) * (1 - .14 * smooth(.05, .02, np.abs(P[..., 1] + .18)))[..., None]; c = np.where((i == 4)[..., None], cu, c); return c, np.where(i == 4, 0, h1)
    D.hide(f1(h.v, D.base_w(*ARM)), .018, arms=True); shoes = footwear(D, "low", sock=(-.005, .06), sole=.024, wide=.008, laces=4, size=512, paint=golf_shoe(*(rgb(q) for q in o["shoe"]), col["sock"], sole=(.93, .90, .84)), rough=.4)
    D.parts.append(gold.part("gold", "e6b957")); D.thin = dict(shoes=.50, top=.48, bottom=.50); hs = dict(DESMOND["hair"], size=256); h.extra = [lambda h, D: [beard(h, hs), hair.moustache(h, hs)]]; hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 1024), bottom=(g, paint_b, 1024), scarf=(g3, paint_s, 512), shoes=shoes)


def desmond_v2_b(): return desmond_v2("matinee")


# ---- the prompter who carries his bag

INGA = dict(
    macro=dict(gender=0, age=.86, muscle=.35, weight=.42, height=.12, proportions=.4, cup=.4, firm=.35, race={"caucasian": .7, "asian": .3}),
    detail={"head-round": .5, "head-age-incr": .1, "eye-scale-incr": .95, "eye-height2-incr": .2, "eye-corner2-down": .2, "nose-point-up": .3, "nose-scale-vert-decr": .3, "nose-point-width-incr": .3, "mouth-angles-up": .5, "mouth-scale-horiz-decr": .1,
            "cheek-volume-incr": .45, "cheek-bones-incr": .5, "chin-width-decr": .35, "chin-height-decr": .15, "ear-scale-incr": .5, "neck-scale-horiz-decr": .25, "measure-shoulder-dist-decr": .3},
    style=dict(head=1.24, eye=1.34, hand=1.14, foot=1.10, eye_open=.0),
    mood={"mouthSmileLeft": .5, "mouthSmileRight": .5, "browInnerUp": .3, "browOuterUpLeft": .3, "browOuterUpRight": .3, "mouthPucker": .1},
    seed=61,
    look=dict(tone="dfa98a", light="ecc0a2", warm="b9735a", blush="cc6456", blush_k=.5, nose_k=.35, lip="b85a58", lip_k=.75, liner_k=.6, liner=.0016, shadow="a87462", shadow_k=.3,
              src="old_caucasian_female/old_lightskinned_female_diffuse.png", detail=.40, iris=.62, pupil=.42, eye=("22303c", "5d7f9c", "b4cfdf"),
              brow=dict(pts=[(.20, .29, .036), (.43, .39, .042), (.68, .39, .032), (.88, .27, .010)], col="b9b4ad", n=420, hair=7, lift=.003), lash=.55, lash_spikes=(8, 0), lash_base=.5, scalp="d8cdc2", scalp_k=.7),
    hair=dict(col=("b8b4ae", "e9e6e0", "ffffff"), curl=.3, contrast=.5, root=.10, tip=.1, sheen=.15, rough=.75, seed=33, size=512, round=.7, n=120),
)


def inga_v2():
    from cast import glasses
    sp = INGA; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h); H = hair.puff(h, dict(sp["hair"], size=.072, core=.93)); D = Dress(h); J = h.J; ink, knit, rib, cream, brass = rgb("24232b"), rgb("c4662f"), rgb("9d4c20"), rgb("f3ead6"), rgb("d9aa4e")
    La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .02; hem = J["l-ankle"][1] + .055
    s, d = trousers(D, yw + .02, hem, .009, .076, .064, slack=-.03); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0); paint_b = paint_trousers(h, rgb("34333d"), yw + .02, hem, 0)
    # a black roll neck, and a cardigan with everything in its pockets
    s1, rs1, d1, f1 = shirt(D, (.056, .055), .032, .019, La - .012, yw + .02, .005, .044, .034, slack=-.02); hv = D.hip - .050; Lc = La - .060
    fv = lambda v, aw: soft_min(deep_neck(h, v, .200, .062, .012, .008), sleeve_field(h, v, aw, Lc), v[:, 1] - hv)
    s2, rs2, d2 = layer(D, fv, hv, .012, waist=.014, slack=-.01, sleeve=Lc, sleeve_r=.058, cuff_r=.050, over=(d1, s1.F), bend=.4, frames=28); d2 = outside(d2 + vnormals(d2, s2.F) * .002, d, s.F, .009, hv + .18); g2 = Garment(h, "top")
    k2 = fv(rs1, parts_of(h, s1)[0]); kp = [k2[q].min() < .030 for q in s1.F]; a = Sheet(s1.F, s1.M, rs1).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp); r1, rr1 = seal(a, a.v, b.v, .008, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr1, panel=top_panels(h, r1, rr1), id=0)
    r2, rr2 = seal(s2, rs2, d2, .012, .0045); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.15); sleeve_cuffs(g2, h, s2, d2, .046, .0055, 4)
    ln = rs2[neck_loop(rs2, s2.F, h)]; yv = ln[:, 1].min(); wv = s2.M @ h.W; on = on_cloth(d2, s2.F); ends = [rs2[l] for l in geo.boundary(s2.F) if rs2[l][:, 1].mean() < yv - .05]; bits, book, pen = Bits(h), Bits(h), Bits(h)
    for k in range(4): p, n = on(.004, yv - .018 - k * (yv - .040 - hv) / 3.3); v, f = disc(p + n * .001, n, .0095, .0042, 12); bits.add(v, f, nearest_w(v, d2, wv))
    # the prompt book looks out of one pocket
    p, n = on(.088, hv + .115); e1 = np.cross([0, 1.0, 0], n); e1 /= np.linalg.norm(e1); c = np.array([p + n * (.004 + .010 * z) + e1 * x * .036 + np.array([.10 * x, 1, 0]) * y * .045 for z in (0, 1) for y in (-1, 1) for x in (-1, 1)]); f = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]]
    f = [q if np.cross(c[q[1]] - c[q[0]], c[q[2]] - c[q[0]]) @ (c[q[0]] - c.mean(0)) > 0 else q[::-1] for q in f]; book.add(c, f, np.repeat(nearest_w(p[None], d2, wv), 8, 0))
    # a pencil through the bun
    sk = h.skull; q = sk.at(hair.direction(np.float64(180), np.float64(60))[None], .045)[0]; v, f = rod(q + np.linspace(-.088, .088, 5)[:, None] * np.array([.93, .34, .10]), .0042, False, 6); pen.add(v, f, rigid(h, len(v)))

    def paint_t(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; fr = N[..., 2] > 0; c = np.broadcast_to(ink, P.shape) * (1 + .05 * np.sin((x + z) * 900))[..., None]; h1 = cloth_folds(P, .8) + .0003 * np.sin((x + z) * 900)
        st = np.sin(y * 330) * np.sin((x + z) * 290); w = np.broadcast_to(knit, P.shape) * (1 + .08 * np.sign(st) * np.sqrt(np.abs(st)) + .06 * fbm(P * 11, 3, 5))[..., None]; hk = .0011 * np.abs(st) + cloth_folds(P, 1.0)
        en, ed = edge_dist(P, [ln]), edge_dist(P, ends); front = np.where(fr & (y < yv + .004), np.abs(x), 1) - .015; rb = np.maximum(smooth(.028, .027, en), np.maximum(smooth(.042, .041, ed), smooth(.0006, -.0006, front))); w = mix(w, rib, rb); hk = hk * (1 - rb) + rb * (.0012 * np.sin((x + y) * 1200) + .0010)
        cut = np.where(fr & (y < yv), np.abs(x + .015), 1); w = w * (1 - .45 * smooth(.0018, .0005, cut))[..., None]; pk = np.where(fr & (A["arm"] < .1), np.maximum(np.abs(y - hv - .075) - .036, np.abs(np.abs(x) - .088) - .044), 1); top = np.where(pk < 0, np.abs(y - hv - .104) - .007, 1)
        w = w * (1 - .4 * smooth(.0018, .0005, np.abs(pk)))[..., None]; w = mix(w, rib, smooth(.0008, -.0008, top)); hk = hk + .0016 * smooth(.0008, -.0008, pk); c = np.where((i == 1)[..., None], w, c); h1 = np.where(i == 1, hk, h1)
        cu = np.broadcast_to(rib, P.shape) * (1 + .10 * np.sin(P[..., 2] * TAU * 26))[..., None]; return np.where((i == 4)[..., None], cu, c), np.where(i == 4, .0010 * np.sin(P[..., 2] * TAU * 26), h1)
    D.hide(f1(h.v, D.base_w(*ARM)), .016, arms=True); shoes = footwear(D, "low", sock=(-.005, .10), sole=.018, laces=4, size=512, paint=golf_shoe(ink, ink * .9, rgb("15141a"), knit, sole=(.95, .93, .88), saddle=False), rough=.7)
    g4 = Garment(h, "band"); bv, bf = H.band; g4.add(bv, bf, rigid(h, len(bv)), id=0); gl = glasses(h, r=.0290, wire=.0026); gl.mat = dict(color=np.ones((8, 8, 3)) * rgb("7a2f3a"), rough=.25)
    D.parts += [gl, bits.part("horn", "f0e2c4", .35, 0), book.part("book", "8c2f3a", .6, 0), pen.part("pencil", "f0b52a", .5, 0)]; D.thin = dict(shoes=.55, top=.60, bottom=.5); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 1024), bottom=(g, paint_b, 1024), shoes=shoes, band=(g4, lambda P, N, i, A: (np.broadcast_to(ink, P.shape) * 1.0, .0006 * noise(P * 300, 1)), 128))
