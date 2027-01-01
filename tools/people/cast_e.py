# SPDX-License-Identifier: Apache-2.0
"""Two champions: one who hunts, one who flies."""
import numpy as np
from scipy import ndimage as nd
import body, geo, hair, skin
from cast import ARM, Dress, Garment, Part, Sheet, cloth_folds, footwear, girdle, golf_shoe, hair_pad, hand_panels, leg_panels, palm_normal, paint_trousers, rigid, top_panels, trousers
from cast_d import SMILE, press, smooth_cheeks
from garment import *
from outfit import *
from paint import *
TAU = 2 * np.pi

__all__ = ["liger_v2", "liger_v2_b", "cory_v2", "cory_v2_b"]

# ---------------------------------------------------------------- shared


def ball_cap(h, y_front, y_back, clear=.0075, high=.020, reach=.078, wide=56, curve=.026):
    """Six panels and a bent peak. Pieces (v, F, id): 0 crown, 1 top of the peak, 2 below it, 3 button. Also the foot of the crown by angle."""
    sk = h.skull; n = 72; a = np.arange(n) * 360 / n - 180; c = np.cos(np.radians(a)); foot = lambda az: y_back + (y_front - y_back) * (.5 + .5 * np.cos(np.radians(az)))
    R = head_ring(sk, a, foot(a), clear); mid = np.array([0, 0, sk.C[2]]); o = (R - mid) * [1, 0, 1]; r0 = np.linalg.norm(o, axis=1, keepdims=True); o = o / r0; r0 = nd.gaussian_filter1d(r0, 2, axis=0, mode="wrap"); base = foot(a)[:, None]; top = sk.top + high
    front = smooth(.15, 1, c)[:, None]; V = []
    for q in (-.10, 0, .10, .22, .35, .48, .60, .71, .81, .90, .97):    # share of the way up; the first row is turned in
        u = max(q, 0); p = 2.35 + 1.0 * front; k = (1 - u ** p) ** (1 / p); seam = 1 - .012 * np.exp(-((a + 30) % 60 - 30) ** 2 / 9)[:, None] * smooth(0, .3, u)
        V.append(mid + o * r0 * k * seam * (1 + .035 * front * np.sin(np.pi * min(u * 1.3, 1))) - o * (.004 if q < 0 else 0) + [0, 1, 0] * (base + (top - base) * u + (.010 if q < 0 else 0)))
    V = np.concatenate(V + [[mid + [0, top, 0]]]); m = len(V) - 1; F = geo.grid(11, n, True) + [[m - n + j, m - n + (j + 1) % n, m] for j in range(n)]; F = F[:n] + flip_out(V, F[n:], sk.C)
    out = [(V, F, 0)]; m = 25; b = np.linspace(-wide, wide, m); e = np.sqrt(np.clip(1 - (b / wide) ** 2, 0, 1)) ** .55; d = np.stack([np.sin(np.radians(b)) * .30, 0 * b, np.ones(m)], 1); d /= np.linalg.norm(d, axis=1, keepdims=True); edge = []
    for un in (0, 1):
        P = []
        for t in np.linspace(0, 1, 7):
            p = head_ring(sk, b, foot(b) + .002, clear + .0005) + d * (reach * e * t)[:, None]; p[:, 1] += .004 - .010 * t * e - .012 * (t * e) ** 2 - curve * (b / wide) ** 2 * np.sqrt(t) * np.clip(e * 1.6, 0, 1) - .0030 * un; P.append(p)
        P = np.concatenate(P); g = geo.grid(7, m); up = np.cross(P[g[m][1]] - P[g[m][0]], P[g[m][2]] - P[g[m][0]])[1] > 0; out.append((P, [q[::-1] for q in g] if up == bool(un) else g, 1 + un)); edge.append(P[-m:])
    E = np.concatenate(edge); out.append((E, flip_out(E, geo.grid(2, m), np.array([0, y_front, sk.C[2]])), 1)); v, f = disc(np.array([0, top - .001, sk.C[2]]), np.array([0, 1.0, 0]), .0085, .005); out.append((v, f, 3))
    return out, foot


def cap_paint(h, foot, main, peak, stitch, hole, mark=None):
    """Panels, eyelets, rows of stitches on the peak and the opening at the back."""
    C = h.skull.C; y0 = foot(0)

    def f(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; an = np.degrees(np.arctan2(x, z - C[2])); u = y - foot(an); r = np.hypot(x, z - C[2]); c = np.broadcast_to(main, P.shape).copy(); h1 = .00008 * np.sin((x + z) * 2400) * np.sin(y * 2400) + .0008 * fbm(P * 30, 3, 2)
        s = np.abs((an + 30) % 60 - 30) * np.pi / 180 * r; cr = i == 0; h1 = h1 - .0011 * smooth(.0018, .0004, s) * cr; c = c * (1 - .30 * smooth(.0014, .0004, s) * cr)[..., None]; th = smooth(.0009, .0004, np.abs(s - .0042)) * (np.sin(u * 1700) > -.3) * cr; c = mix(c, stitch, .8 * th); h1 = h1 + .0004 * th
        ho = np.hypot((np.abs(an + 180 - 360 * (an > 0)) * .0017 * 1.0), np.maximum(u - .013, 0)); op = (np.abs(an) > 138) & (u > .013) & (ho < .036) & cr; c = np.where(op[..., None], hole, c); rim = smooth(.0022, .0010, np.abs(ho - .0372)) * (np.abs(an) > 130) * (u > .010) * cr; c = mix(c, stitch, .7 * rim); h1 = np.where(op, 0, h1 + .0008 * rim)
        ey = np.hypot(np.abs((an % 60) - 30) * np.pi / 180 * r, u - .058); k = cr & (np.abs(an) < 120); c = mix(c, main * .35, smooth(.0018, .0012, ey) * k); h1 = h1 + .0006 * smooth(.0012, .0004, np.abs(ey - .0026)) * k
        if mark:
            q, w = mark(x, y - y0 - .031, N); c = mix(c, q, w * cr * (z > C[2])); h1 = h1 + .0009 * w * cr * (z > C[2])
        c = np.where((i == 1)[..., None], peak, c); q = P[..., 1] * 0 + np.hypot(x * .80, z - C[2] - .02); row = (q % .0092) - .0046; th = smooth(.0009, .0004, np.abs(row)) * (np.sin(an * 14) > -.4) * (i == 1); c = mix(c, stitch, .45 * th); h1 = np.where(i == 1, .0004 * th, h1)
        c = np.where((i == 2)[..., None], peak * .62, c); c = np.where((i == 3)[..., None], peak, c); return c, h1
    return f


def add_cap(h, pieces, paint, size=1024):
    g = Garment(h, "hat")
    for V, F, i in pieces: g.add(V, F, rigid(h, len(V)), panel=(np.array([V[f].mean(0)[2] for f in F]) > h.skull.C[2]) * 1 if i == 0 else None, id=i, boost=.8 if i == 2 else 1.1)
    return g, paint, size


def mock_neck(g, h, loop, worn, high=.030, ease=.0045, n=64, front=.40, give=.003):
    """A snug knitted collar that stands up along the neck."""
    p = resample(loop, n); q = p.copy()
    for _ in range(5): q = .5 * q + .25 * (np.roll(q, 1, 0) + np.roll(q, -1, 0))
    b = h.bvh(); c0 = h.J["neck"]; lean = np.array([0, 1.0, .28]); rows = []
    low = None
    for dy, o in ((-.006, .0015), (.0, .0022), (.007, .0014), (high * .35, .0010), (high * .70, .0004), (high, .0006), (high + .0016, -.0006), (high, -.0020), (high * .5, -.0024)):
        a = np.array([0, 1, 0]) * 1.0; P = []
        for v in q:
            y = v[1] + dy * (1 - front * smooth(c0[2], c0[2] + .06, v[2])); m = np.array([0, y, c0[2] + .006 + .28 * (y - c0[1])]); d = (v - m) * [1, 0, 1]; d /= np.linalg.norm(d); x = b.ray_cast(m.tolist(), d.tolist(), .2); r = x[3] if x[0] is not None else np.linalg.norm((v - m) * [1, 0, 1])
            P.append((m, d, r))
        r = nd.gaussian_filter1d([x[2] for x in P], 2.5, mode="wrap"); low = r if low is None else low; r = np.minimum(r, low + give) + ease + o; ring = np.array([m + d * s for (m, d, _), s in zip(P, r)]); k = smooth(.013, -.004, dy); rows.append(ring * (1 - k) + (q + [0, dy, 0] + np.array([x[1] for x in P]) * (o + .001)) * k)
    V = np.concatenate(rows); F = flip_out(V[:n * 6], geo.grid(6, n, True), c0 + [0, .02, 0]); G = geo.grid(9, n, True)[5 * n:]; f = G[-1]; inn = np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ ((V[f[0]] - c0) * [1, 0, 1]) < 0; G = G if inn else [x[::-1] for x in G]; L = np.linalg.norm(np.roll(q, -1, 0) - q, axis=1).sum(); yy = np.cumsum([0, .006, .007, high * .35 - .007, high * .35, high * .3, .002, .002, high * .5])
    uv, ft = [], []
    for k, f in enumerate(F + G): i, j = divmod(f[0], n); w = max(x % n for x in f) == n - 1 and min(x % n for x in f) == 0; uv.append(np.array([((x % n + (n if w and x % n == 0 else 0)) / n * L, yy[x // n]) for x in f])); ft.append([x + (10 ** 6 if w and x % n == 0 else 0) for x in f])
    w = nearest_w(rows[1], *worn); W = np.concatenate([w * (1 - k) + nearest_w(r, h.v[:13380], h.W[:13380], 6) * k for r, k in zip(rows, (0, 0, .1, .3, .6, .8, .8, .8, .5))]); g.add(V, F + G, W, np.c_[V[:, 0], np.repeat(yy, n), V[:, 2]], uv=uv, ft=ft, id=2, boost=1.2)
    top = rows[5]; an = np.arctan2(top[:, 0] - c0[0], top[:, 2] - c0[2]); o = np.argsort(an); return lambda v: np.interp(np.arctan2(v[:, 0] - c0[0], v[:, 2] - c0[2]), an[o], top[o, 1], period=TAU)


def tuck_in(h, v, F, y, low=.010, gap=.003):
    """Draws the foot of a shirt in, so that the trousers close over it."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(h.v[:13380].tolist(), [list(map(int, f)) for f in h.bodyF]); v = v.copy()
    for i in np.where((v[:, 1] < y + low * 1.6) & (np.abs(v[:, 0]) < .25))[0]:
        p, m, _, _ = t.find_nearest(v[i].tolist()); k = smooth(y + low * 1.6, y, v[i, 1]); v[i] = v[i] * (1 - k) + (np.array(p) + np.array(m) * gap) * k
    return v


def belt(h, g, y, src, width=.034, ease=.013, thick=.0028, id=2):
    """A belt over the seam between shirt and trousers. Returns the buckle: points and faces."""
    lp = girdle(h, y, 72, ease); b = band(h, lp, nearest_w(lp, *src), np.array([0, 1.0, 0]), width, thick); g.add(b[0], b[1], b[2], np.c_[b[0][:, 0], np.repeat([-.5, -.5, -.3, .3, .5, .5], 72), b[0][:, 2]], uv=b[3], ft=b[4], id=id)
    f = lp[int(np.argmax(lp[:, 2]))]; z = f[2] + thick * 1.1; X, Y = .021, width * .60; P = lambda s, dz: np.array([[f[0] + X * s * a, y + Y * s * c, z + dz - .6 * (X * s * a) ** 2 / .1] for a, c in ((-1, -.72), (-.8, -1), (.8, -1), (1, -.72), (1, .72), (.8, 1), (-.8, 1), (-1, .72))])
    V = np.concatenate([P(1, 0), P(1, .0030), P(.93, .0042), P(.66, .0042), P(.62, .0022)]); F = geo.grid(5, 8, True) + [[32 + j for j in range(8)]]; return V, flip_out(V, F, np.array([f[0], y, z - .02]))


def white_glove(D, trim, size=512):
    h = D.h; s, u, o = glove(D, "l"); g = Garment(h, "glove"); g.add(s.v, s.F, s.M @ h.W, panel=hand_panels(h, s, "l"), id=0); pn = palm_normal(h, "l"); white = rgb("f7f5f1")

    def f(P, N, i, A):
        q = P - o; x = q @ u; w = q @ np.cross(u, pn); bk = N @ pn < -.35; c = np.broadcast_to(white, P.shape) * (1 + .03 * fbm(P * 90, 2, 3))[..., None]; tab = bk & (x > -.008) & (x < .024) & (np.abs(w) < .019 - .2 * np.maximum(x - .012, 0)); c = np.where(tab[..., None], trim, c); h1 = knit(P, 1800, .00005) + .0008 * tab
        for q in (-.016, 0, .016): l = smooth(.0012, .0004, np.abs(w - q)) * bk * (x > .034) * (x < .070); c = c * (1 - .20 * l)[..., None]; h1 = h1 - .0006 * l
        c = mix(c, trim, smooth(.0022, .0014, np.abs(x + .0095))); return c, h1
    return g, f, size


# ---------------------------------------------------------------- Liger Goods

def goatee(h, D, col, P, N, q):
    """A trimmed moustache that runs round the mouth into a small beard on the chin."""
    X, Y, Z = np.abs(q[..., 0]), q[..., 1], q[..., 2]; w = nd.gaussian_filter(noise(P * 900, 5), .6); e = .012 * noise(P * 260, 4)
    up = np.interp(X, [0, .10, .30, .52, .62], [-.80, -.765, -.80, -.93, -1.02]); must = smooth(up + .04, up - .03, Y + e) * smooth(-1.10, -1.03, Y + e) * smooth(.62, .54, X + e)
    side = smooth(.105, .060, np.abs(X - .575 + .10 * smooth(-1.2, -1.55, Y)) + e) * smooth(-.96, -1.04, Y) * smooth(-1.85, -1.6, Y) * .85; w2 = np.interp(Y, [-2.05, -1.85, -1.55, -1.38], [.24, .44, .52, .56]); low = np.interp(X, [0, .10, .22, .5], [-1.36, -1.42, -1.50, -1.47])
    chin = smooth(w2 + .05, w2 - .05, X + e) * smooth(low + .03, low - .04, Y + e) * smooth(-2.15, -1.95, Y); soul = smooth(.085, .045, X + e) * smooth(-1.30, -1.35, Y) * smooth(-1.6, -1.45, Y)
    k = np.clip(np.maximum(np.maximum(must, side), np.maximum(chin, soul)), 0, 1) * smooth(-.6, -.2, Z) * (1 - np.clip(h.lip * 1.5, 0, 1)); return mix(col, rgb(D["beard"]), k * np.clip(.90 + .10 * w, 0, 1))


LIGER = dict(
    macro=dict(gender=1, age=.68, muscle=.80, weight=.50, height=.76, proportions=.85, race={"african": .55, "asian": .45}),
    detail={"head-square": .30, "head-oval": .30, "head-fat-decr": .35, "head-scale-vert-incr": .10, "eye-scale-incr": .55, "eye-corner2-up": .12, "eye-height2-decr": .10, "eye-bag-decr": .5,
            "nose-scale-horiz-incr": .15, "nose-nostrils-width-incr": .20, "nose-scale-vert-incr": .10, "nose-volume-decr": .1, "mouth-scale-horiz-incr": .20, "mouth-upperlip-volume-incr": .10, "mouth-lowerlip-volume-incr": .20,
            "cheek-bones-incr": .75, "cheek-volume-decr": .25, "chin-width-incr": .35, "chin-prominent-incr": .40, "chin-bones-incr": .45, "chin-height-incr": .15, "eyebrows-trans-down": .20, "ear-scale-decr": .10,
            "neck-scale-horiz-incr": .30, "torso-vshape-incr": .55, "measure-shoulder-dist-incr": .45, "measure-waist-circ-decr": .35, "stomach-tone-incr": .7, "torso-muscle-pectoral-incr": .35, "torso-muscle-dorsi-incr": .4},
    style=dict(head=1.17, eye=1.24, hand=.93, foot=1.06, eye_open=-.02),
    mood={"mouthSmileLeft": .22, "mouthSmileRight": .10, "browDownLeft": .16, "browDownRight": .22, "eyeSquintLeft": .10, "eyeSquintRight": .10},
    seed=52, scale=.94,
    look=dict(tone="99623f", light="b47a52", warm="74412a", blush="a04c36", blush_k=.28, nose_k=.18, lip="8f5146", lip_k=.55, liner_k=.75, liner=.0020, shadow="5e3726", shadow_k=.35, beard="1c1411", extra=goatee,
              src="middleage_african_male/middleage_darkskinned_male_diffuse.png", detail=.30, **dict(SMILE, soft=60), iris=.60, pupil=.42, eye=("1b0e08", "4a2a16", "8a5730"), scalp="1d1511", scalp_k=.92,
              brow=dict(pts=[(.17, .24, .062), (.42, .32, .078), (.68, .33, .060), (.94, .20, .018)], col="1a120f", n=620, hair=7, lift=.003), lash=.42, lash_shut=.003, lash_spikes=(6, 0), lash_base=.6),
    hair=dict(col=("0b0808", "1d1512", "3a2b24"), curl=.7, root=.1, tip=.05, sheen=.15, rough=.85, seed=23, contrast=.7),
)

LIGER_LOOKS = {
    # red for the last round, always
    "main": dict(shirt="a5101f", dark="7a0915", neck="mock", trouser="25262c", seam="3d3f48", belt="17181c", cap="1d1e23", peak="1d1e23", stitch="43454f", shoe=("1f2026", "8f1220", "0f1013"), sole=(.90, .89, .87), glove="1d1e23"),
    # the other three days
    "grey": dict(shirt="a9adb5", dark="8d929c", neck="collar", trouser="f1efea", seam="cfccc4", belt="f7f6f2", cap="f6f5f1", peak="8d929c", stitch="c4c6cb", shoe=("f8f7f4", "8d929c", "33353c"), sole=(.94, .93, .91), glove="8d929c"),
}


def crop(h, look, ln, _):
    """Hair a few days from the clippers."""
    H = hair.Hair(h); H.cap(ln, (180, 70), cols=72, rows=8, lift=.0034, ridge=.0004, k=21, stop=.97); return H


def liger_v2_b(): return liger_v2("grey")
def liger_v2(kind="main"): return champion(LIGER, LIGER_LOOKS[kind], crop, stripes)


def stripes(P, x, y, z, ax, arm, ta, Ls, sh):
    """Faint stripes that grow out of the sides."""
    w = .010 * noise(P * 26, 8); q = (y * 1.0 + .55 * ax + w) / .040; tip = np.where(arm, smooth(.10, .02, Ls - ta), smooth(.075, .150, ax + .25 * w)); return .85 * smooth(.10, -.02, np.abs((q % 1) - .5) - .24 * tip) * smooth(.02, .30, tip)


def champion(sp, o, cut, mark):
    """Tucked shirt, belt, golf trousers, one glove and a cap."""
    h = body.Human(sp); h.bvh(); smooth_cheeks(h); h.bvh(); h.skull = hair.Skull(h); cap_at = h.J["l-eye"][1] + .060, h.J["l-eye"][1] + .012; H = cut(h, sp["hair"], hair.line(hair.HAIRLINE_M), cap_at); col = {k: rgb(v) for k, v in o.items() if isinstance(v, str) and k != "neck"}; D = Dress(h); J = h.J; sh = J["l-shoulder"][1]; La = h.arm(J["l-hand"][None])[0][0]; yw = J["spine-4"][1] + .012; hem = J["l-ankle"][1] + .006
    # trousers, shirt tucked in, belt
    s, d = trousers(D, yw + .012, hem, .0095, .078, .094, slack=-.035); r, rest = seal(s, s.v, d); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0); pt = paint_trousers(h, col["trouser"], yw + .012, hem, 0, seam=col["seam"])
    Ls = La * .40; s1, rs, d1, f1 = shirt(D, (.063, .063), .016, .036, Ls, yw - .012, .0060, .066, .069, waist=.004, slack=-.035, frames=34); d1 = tuck_in(h, d1, s1.F, yw + .010); r1, rr = seal(s1, rs, d1, .012, .0035); g2 = Garment(h, "top"); g2.add(r1.v, r1.F, r1.M @ h.W, rr, panel=top_panels(h, r1, rr), id=0); lo = neck_loop(d1, s1.F, h); src = (d1, s1.M @ h.W); arms = [rs[l] for l in geo.boundary(s1.F) if abs(rs[l][:, 0].mean()) > .1]
    if o["neck"] == "mock": mock_neck(g2, h, d1[lo], src)
    else: collar(g2, d1[lo], (d1, s1.F), h, stand=.024, fall=.044, point=.018, gap=.012, lift=.005, splay=.6, open_=.25)
    bv, bf = belt(h, g, yw + .008, (h.v[:13380], h.W[:13380])); D.parts.append(Part("gold", bv, bf, [np.zeros((len(q), 2)) + .5 for q in bf], nearest_w(bv, h.v[:13380], h.W[:13380]), {}, dict(color=np.ones((8, 8, 3)) * rgb("c9ccd2"), rough=.25, metal=.9)))
    yn = rs[lo][:, 1].min(); zc = J["l-shoulder"][2] - .005

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; arm = (ta > .06) & (ax > J["l-shoulder"][0]); fr = N[..., 2] > 0; c = np.broadcast_to(col["shirt"], P.shape).copy(); h1 = .00005 * np.sin((x + z) * 2300) * np.sin(y * 2300) + cloth_folds(P, .9)
        # raglan seam from the neck to the arm pit
        rg = (sh + .035 - y) * .62 - (ax - J["l-shoulder"][0] * .42) * .78; rag = np.where(y > sh - .12, np.abs(rg), 1); st = mark(P, x, y, z, ax, arm, ta, Ls, sh); c = mix(c, col["dark"], st); h1 = h1 + .0004 * st
        c = c * (1 - .25 * smooth(.0014, .0004, rag))[..., None]; h1 = h1 - .0010 * smooth(.0017, .0004, rag) + .0004 * smooth(.0008, .0003, np.abs(rag - .004)) * (np.sin((x + y + z) * 1500) > -.4)
        e = edge_dist(P, arms); c = c * (1 - .20 * smooth(.0014, .0005, np.abs(e - .021)))[..., None]; h1 = h1 - .0008 * smooth(.0015, .0004, np.abs(e - .021))
        if o["neck"] != "mock":
            pl = fr & (y < yn + .02) & (y > yn - .110); bx = np.abs(ax - .015); c = c * (1 - .16 * smooth(.0014, .0004, np.where(pl, bx, 1)))[..., None]; h1 = h1 + .0010 * (pl & (ax < .015)); b = np.where(pl, np.hypot(x, (y - yn + .018) % .036 - .018), 1); c = mix(c, rgb("fbfaf6"), smooth(.0050, .0042, b)); h1 = h1 + .0010 * smooth(.0050, .0036, b); d_, ed = P[..., 0], P[..., 1] - 5; cc = mix(np.broadcast_to(rgb("faf9f5"), P.shape), col["dark"], .9 * smooth(.0016, .0008, np.abs(np.minimum(ed, d_ + .002) - .0075)))
        else: yy = P[..., 1]; an = np.arctan2(x, z - J["neck"][2]); cc = np.broadcast_to(col["shirt"], P.shape) * (1 - .10 * (np.sin(an * 150) > .1) - .12 * smooth(.003, .0, np.abs(yy - .008)))[..., None]
        c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, .0004 * np.sin(np.arctan2(x, z - J["neck"][2]) * 150) if o["neck"] == "mock" else 0, h1); return c * (1 + .05 * fbm(P * 9, 3, 6))[..., None], h1

    def paint_low(P, N, i, A):
        c, h1 = pt(P, N, i, A); t = P[..., 1]; b = np.broadcast_to(col["belt"], P.shape) * (1 + .06 * noise(P * 300, 2))[..., None]; ln = smooth(.05, .0, np.abs(np.abs(t) - .38)); b = b * (1 + .25 * ln)[..., None]; return np.where((i == 2)[..., None], b, c), np.where(i == 2, -.0004 * ln, h1)
    D.hide(f1(h.v, D.base_w(*ARM)), .016, arms=True); a, b, c = (rgb(q) for q in o["shoe"]); shoes = footwear(D, "low", sock=(-.005, .05), sole=.020, laces=5, size=512, paint=golf_shoe(a, b, c, col["trouser"], sole=o["sole"]), rough=.42)
    cp, foot = ball_cap(h, *cap_at, clear=sp.get("cap_clear", .0075)); D.thin = dict(glove=.5, shoes=.55, top=.62, bottom=.55, hat=.85); D.mats = dict(bottom=dict(rough=.72), top=dict(rough=.74), hat=dict(rough=.8)); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_top, 1024), bottom=(g, paint_low, 1024), glove=white_glove(D, col["glove"]), shoes=shoes, hat=add_cap(h, cp, cap_paint(h, foot, col["cap"], col["peak"], col["stitch"], rgb(sp["look"]["scalp"]))))


# ---------------------------------------------------------------- Cory Gilroy

CORY = dict(
    macro=dict(gender=1, age=.68, muscle=.80, weight=.44, height=.50, proportions=.75, race={"caucasian": 1.0}),
    detail={"head-round": .20, "head-square": .35, "head-scale-vert-incr": .10, "eye-scale-incr": .50, "eye-corner2-down": .20, "eye-height2-incr": .10, "eye-trans-out": .15, "eye-bag-decr": .6,
            "nose-scale-vert-decr": .10, "nose-point-up": .25, "nose-point-width-incr": .35, "nose-hump-decr": .3, "nose-scale-horiz-incr": .20, "mouth-scale-horiz-incr": .45, "mouth-angles-up": .35, "mouth-lowerlip-volume-incr": .15, "mouth-trans-down": .10,
            "cheek-volume-incr": .10, "cheek-bones-incr": .40, "chin-width-incr": .40, "chin-bones-incr": .40, "chin-prominent-incr": .25, "ear-scale-incr": .45, "ear-wing-incr": .45,
            "neck-scale-horiz-incr": .25, "neck-scale-vert-decr": .15, "torso-vshape-incr": .40, "measure-shoulder-dist-incr": .30, "measure-waist-circ-decr": .30, "stomach-tone-incr": .8, "torso-muscle-pectoral-incr": .3, "measure-thigh-circ-incr": .25},
    style=dict(head=1.16, eye=1.22, hand=.96, foot=1.08, eye_open=.01),
    mood={"mouthSmileLeft": .42, "mouthSmileRight": .52, "browInnerUp": .22, "browOuterUpLeft": .18, "browOuterUpRight": .10, "cheekSquintLeft": .15, "cheekSquintRight": .18},
    seed=67, scale=1.07, cap_clear=.0105,
    look=dict(tone="edc0a0", light="f7d3b8", warm="cc8262", blush="dc6b54", blush_k=.26, nose_k=.22, lip="c07468", lip_k=.55, liner_k=.55, liner=.0015, shadow="b98570", shadow_k=.35,
              src="young_caucasian_male/young_lightskinned_male_diffuse.png", detail=.20, freckles=.60, stubble=.42, stubble_col="5a3a28", **SMILE, iris=.62, pupil=.42, eye=("2a2a1c", "7d7444", "c6b77a"), scalp="3a2618", scalp_k=.85,
              brow=dict(pts=[(.18, .36, .056), (.42, .46, .070), (.68, .44, .052), (.92, .30, .014)], col="35231a", n=560, hair=7, lift=.003), lash=.5, lash_spikes=(7, 0), lash_base=.55),
    hair=dict(col=("170e09", "3b2417", "6d472d"), curl=.40, contrast=.7, root=.25, tip=.25, sheen=.30, rough=.6, seed=29, round=.6, size=512),
)

CORY_LOOKS = {
    "main": dict(shirt="1f6fb8", dark="6db4e6", neck="collar", trouser="e4dcc9", seam="c2b9a4", belt="f4f1e8", cap="f5f3ec", peak="1f6fb8", stitch="b9c9d6", shoe=("f7f6f2", "1f6fb8", "d8d3c4"), sole=(.95, .94, .92), glove="1f6fb8"),
    "navy": dict(shirt="f4f3ef", dark="1f2c4d", neck="collar", trouser="26324f", seam="3c4a6c", belt="f4f1e8", cap="1f2c4d", peak="1f2c4d", stitch="8d9ab8", shoe=("f7f6f2", "1f2c4d", "33405f"), sole=(.95, .94, .92), glove="1f2c4d"),
}


def rain(P, x, y, z, ax, arm, ta, Ls, sh):
    """Slanting rain, thick at the shoulders and gone at the belt."""
    u = (x + z * .6 + .35 * y) / .0115; k = np.floor(u); rnd = (lambda q: q - np.floor(q))(np.sin(k * 127.1) * 43758.5453); v = (y + rnd * .31) / (.050 + .035 * rnd); f = np.abs((v % 1) - .5); fall = np.where(arm, 1 - .55 * ta / Ls, smooth(sh - .36, sh - .02, y))
    return .9 * smooth(.20, .10, np.abs((u % 1) - .5)) * smooth(.04, -.04, f - .42 * fall) * smooth(.02, .25, fall)


def curls(h, look, ln, cap):
    """Thick curls that push out from under a cap at the temples, over the ears and at the nape."""
    H = hair.Hair(h); sk, r = H.sk, H.rng; H.cap(ln, (180, 70), cols=72, rows=8, lift=.0050, ridge=.0010, k=21, stop=.97)
    foot = lambda az: cap[1] + (cap[0] - cap[1]) * (.5 + .5 * np.cos(np.radians(az)))

    def edge(az):    # how high the cap sits here, as an angle
        e = np.linspace(-30, 60, 46); y = sk.at(hair.direction(np.full(46, az), e), 0)[:, 1]; return float(np.interp(foot(az), y, e))
    n = look.get("n", 170)
    for i in range(n):
        q = (i * .618034) % 1; a = 36 + 144 * (i + .5) / n; az = a if i % 2 else -a; lo, hi = float(ln(np.float64(abs(az)))), edge(az)
        if hi - lo < 1: lo = hi - 3
        el = lo + (hi - lo) * (.02 + .98 * q); d = hair.direction(np.float64(az), np.float64(el)); up = np.array([0, 1.0, 0]) - d * d[1]; up /= np.linalg.norm(up); sd = np.cross(up, d); k = q ** 1.5 * smooth(30, 60, abs(az))
        u = np.linspace(0, 1, 9); turn = r.uniform(-.9, .9); s1 = sd * np.cos(turn) + up * np.sin(turn); s2 = np.cross(d, s1); s2 *= np.sign(s2 @ -up) or 1; w = (u - .5) * r.uniform(3.6, 5.0); R = r.uniform(.0085, .0135)
        out = .0065 + .0085 * k + R * (.25 + .75 * np.sin(np.pi * u)) * r.uniform(.5, 1.0); c = sk.at(d[None], 0)[0] - up * R * .7; P = c + d * out[:, None] + (s1 * np.sin(w)[:, None] + s2 * (np.cos(w) - .3)[:, None]) * R
        N = d * .9 + (s1 * np.sin(w)[:, None] + s2 * np.cos(w)[:, None]) * .7; N /= np.linalg.norm(N, axis=1, keepdims=True)
        H.lock(P, N, r.uniform(.0095, .0140), .36, i % 4, seg=2, prof=lambda x: smooth(-.35, .25, x) * (1 - .65 * smooth(.7, 1.05, x)))
    return H


def cory_v2_b(): return cory_v2("navy")
def cory_v2(kind="main"): return champion(CORY, CORY_LOOKS[kind], curls, rain)
