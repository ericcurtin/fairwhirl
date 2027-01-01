# SPDX-License-Identifier: Apache-2.0
"""Sleek hair as smooth combed sheets: a centre part, tucked behind the ears and long down the back."""
import numpy as np
from scipy import ndimage as nd
from scipy.interpolate import PchipInterpolator
import geo
from hair import Hair, chain, direction, line, slerp
from paint import *
from skin import Part

CAP, SHEET = .25, .80    # the picture from left to right: closed hair, hair with ragged ends, four thin locks


def picture(look, size=2048):
    """Colour, cut-out and normals of straight combed hair. Roots at the top."""
    S = size; r = np.random.default_rng(look.get("seed", 1)); lo, mid, hi = (rgb(c) for c in look["col"]); v, u = np.mgrid[0:S, 0:S] / S
    def streaks(a, b): n = nd.zoom(nd.gaussian_filter(r.normal(size=(S // 16, S)), (a * S / 32768, b * S / 2048), mode=("nearest", "wrap")), (16, 1), order=1); return n / n.std()
    fine, lock, wide = streaks(260, .9), streaks(420, 5), streaks(700, 26); k0 = look.get("streak", 1); q = np.clip(.30 + k0 * (.10 * fine + .09 * lock + .08 * wide), 0, 1)
    c = mix(np.broadcast_to(lo, (S, S, 3)), mid, smooth(.1, .7, q))
    warm = smooth(look.get("warm_from", .45), 1.0, v + .05 * lock) * look.get("warm", .8) * (u > CAP); c = mix(c, hi * (.80 + .35 * q[..., None]), warm)
    c = mix(c, np.clip(mid * 2.1 + .03, 0, 1), look.get("sheen", 0) * (np.exp(-((v - .185 - .012 * lock) / .040) ** 2) + .5 * np.exp(-((v - .30 - .015 * lock) / .06) ** 2)) * smooth(.12, .55, q))    # the silky band where the head turns
    if look.get("sheen_wide"): c = mix(c, np.clip(mid * 2.2 + .03, 0, 1), look["sheen_wide"] * np.exp(-((v - .17) / .095) ** 2) * (.55 + .45 * smooth(.10, .60, q)))    # one broad soft light on each side of the parting
    c = c * (1 - look.get("root", .2) * smooth(.10, 0, v))[..., None]
    a = np.ones((S, S)); w = nd.gaussian_filter1d(r.normal(size=S), 9 * S / 2048, mode="wrap"); w /= w.std(); w2 = nd.gaussian_filter1d(r.normal(size=S), 2 * S / 2048, mode="wrap"); w2 /= w2.std()
    end = .945 - look.get("ragged", 1) * (.030 * w + .035 * np.abs(w2)); m = (u > CAP) & (u < SHEET); a[m] = (v < end[None])[m]
    n = 4; cw = (1 - SHEET) / n
    for k in range(n):    # thin locks that run out in a point
        x = (u - SHEET - k * cw) / cw; m = (x >= 0) & (x < 1); half = .42 * smooth(-.02, .10, v) * (1 - .8 * smooth(.35, 1.0, v)) + .04 * w2; a[m] = (np.abs(x - .5 - .06 * np.sin(v * 5 + k)) < half)[m]
    e = (u < CAP) & (v < .04); a[e] = (v > .008 + .012 * np.abs(w2))[e]
    e = (u > CAP - .012) & (u < CAP); x = np.abs((u - CAP + .006) / .006); n = nd.gaussian_filter1d(r.normal(size=S), 5 * S / 2048); n = (n / n.std())[:, None]
    c = np.where(e[..., None], mix(c, rgb(look.get("part_col", "7a5442")), np.clip(look.get("part_soft") * smooth(1.0, .0, x + .06 * n), 0, 1) * (1 - .45 * v)) if look.get("part_soft") else rgb(look.get("part_col", "7a5442")), c)    # the skin of the part
    g = .6 * fine + .8 * lock + .5 * wide; gx = np.gradient(g, axis=1) * S / 2048; N = np.stack([-gx * look.get("comb", .16), 0 * gx, np.ones_like(g)], -1); N /= np.linalg.norm(N, axis=-1, keepdims=True)
    return np.clip(c, 0, 1), a.astype(float), N * .5 + .5


class Sleek(Hair):
    CAP = CAP - .015

    def part(s, look, name="hair"):
        c, a, n = picture(look, look.get("size", 2048)); V = np.concatenate(s.V); k = .8 if look.get("tail") == "curls" else look.get("round", .3); o = V - np.concatenate(s.C); o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-6)
        N = geo.vnormals(V, s.F); N = N * np.where((N * o).sum(1, keepdims=True) < 0, -1, 1) * (1 - k) + o * k
        p = Part(name, V, s.F, s.U, np.concatenate(s.W), {}, dict(color=c, alpha=a, normal=n, normal_k=.8, rough=look.get("rough", .42), double=True, cut=.5)); p.n = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-6)
        return p

    def sheet(s, P, u, W, C, v1=1.0):
        """P (strands, points, 3), roots first. u: place in the picture for each strand."""
        n, m = P.shape[:2]; l = np.concatenate([np.zeros((n, 1)), np.cumsum(np.linalg.norm(np.diff(P, axis=1), axis=2), 1)], 1); UV = np.stack([np.repeat(u[:, None], m, 1), .998 - l / l[:, -1:] * .99 * v1], -1).reshape(-1, 2)
        V = P.reshape(-1, 3); C = C.reshape(-1, 3); F = geo.grid(n, m); f = F[len(F) // 2]
        if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - C[f[0]]) < 0: F = [q[::-1] for q in F]
        s._add(V, F, [UV[f] for f in F], W, C)


def crown_up(sk, look):
    """More height over the crown for the hair and all that lies on it; the hairline stays."""
    if look.get("crown_up"): el = np.arange(-75, 91, 5.0)[:, None]; e0 = 44 - 10 * smooth(35, 80, np.abs(np.arange(-180, 181, 5.0))); sk.r = sk.r + look["crown_up"] * np.clip((el - e0) / (90 - e0), 0, 1) ** .9 * smooth(e0, e0 + 14, el)


def full(h, w): return np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1])))


def long_straight(h, look):
    H = Sleek(h, h.skull); sk = H.sk; crown_up(sk, look); r = H.rng; J = h.J; neck = J["neck"]; sh = J["l-shoulder"][1]; ln = line(look["line"]); b = h.bvh(); sm = nd.gaussian_filter1d
    H.cap(ln, (0, 86), cols=64, rows=10, lift=look.get("cap_lift", .003), ridge=.0, k=31)
    low = neck[1] - look.get("long", .22); y0 = sk.C[1] - .012; zc = .5 * (neck[2] + J["spine-3"][2])

    def body(az, y):    # how far the back is from the middle
        az = az + .7    # a ray along the seam in the middle slips through
        d = np.array([np.sin(np.radians(az)), 0, np.cos(np.radians(az))]); c = np.array([0, y, zc]); q = b.ray_cast((c + d * .6).tolist(), (-d).tolist(), .6)[0]
        return .10 if q is None else float(np.linalg.norm(np.array(q) - c))
    ga = np.arange(-180, 181, 12.0); gy = np.linspace(low - .08, neck[1] + .02, 15); R = nd.gaussian_filter(np.array([[min(body(a, y), .185) for a in ga] for y in gy]), (.8, .8), mode=("nearest", "wrap"))
    rb = lambda a, y: nd.map_coordinates(R, [np.clip((y - gy[0]) / (gy[1] - gy[0]), 0, 14), ((a + 180) % 360) / 12], order=1, mode="nearest")
    fore = direction(np.float64(0), np.float64(ln(0)) + .5); crown = direction(np.float64(180), np.float64(look.get("crown", 66)))
    # the strand at the very front follows the hairline to the ear and goes behind it
    fa, fe = np.array(look["front"], float).T; ft = np.r_[0, np.cumsum(np.hypot(np.diff(fa), np.diff(fe)))]; ft /= ft[-1]; FA, FE = PchipInterpolator(ft, fa), PchipInterpolator(ft, fe)

    def strand(u, side, lift, L, n=20, m=12, to=None):
        x = np.linspace(0, 1, n)[:, None]; top = slerp(fore, crown, min(u / .62, 1)); ear = 108 + 72 * u ** .85; bot = direction(np.float64(ear), np.float64(-16 - 8 * u)); S = slerp(top, bot, x)
        w = np.exp(-(u / look.get("front_w", .17)) ** 2); d = S * (1 - w) + direction(FA(x[:, 0]), FE(x[:, 0])) * w; d /= np.linalg.norm(d, axis=1, keepdims=True); d = d * [side, 1, 1]
        d = d + np.array([side * .012, 0, 0]) * (1 - smooth(0, .12, x)) * (1 - .97 * smooth(.28, .50, u)); d /= np.linalg.norm(d, axis=1, keepdims=True); t = x[:, 0]; hgt = look.get("front_up", .0014) + lift * (.25 + .75 * smooth(0, .35, t)) * (.6 + .4 * smooth(.05, .35, u)) + look.get("volume", .006) * np.sin(np.pi * np.clip(t * 1.1, 0, 1)) * smooth(.0, .3, u) ; P = sk.at(d, hgt)
        p = P[-1]; rh = np.hypot(p[0], p[2] - zc); ah = np.degrees(np.arctan2(p[0], p[2] - zc)); a1 = side * (np.interp(u, [0, .03, .07, .13, .22, .35, 1], [27, 38, 52, 76, 104, 134, 180]) if to is None else to); ye = neck[1] - L; ys = np.linspace(p[1], ye, m + 1)[1:]; g = smooth(p[1], sh + .01, ys)
        az = ah + ((a1 - ah + 180) % 360 - 180) * g; az = np.where(abs(ah) > 179, side * 180, az); on = rb(az, ys) + .007 + lift + look.get('clear', 0) * smooth(sh + .06, sh - .03, ys) + (0 if to is None else .009) * smooth(sh + .05, sh, ys) + np.interp(ys, [sh - .16, sh - .06, sh + .09, sh + .16], [.006, .018, .018, 0]) * np.exp(-((180 - np.abs(az)) / 40) ** 2);    # cloth lies high at the base of the neck
        rad = np.maximum(rh + (on - rh) * smooth(p[1] - .02, sh - .05, ys) + look.get('wide', 0) * np.sin(np.pi * np.clip((p[1] - ys) / (p[1] - sh + .10), 0, 1)) * (1 - u) - .020 * smooth(.40, .80, u) * np.sin(np.pi * np.clip((p[1] - ys) / (p[1] - sh + .06), 0, 1)), on * smooth(sh + .16, sh + .095, ys))
        Q = np.stack([np.sin(np.radians(az)) * rad, ys, zc + np.cos(np.radians(az)) * rad], 1); P = np.concatenate([P, Q]); P = np.concatenate([P[:1], sm(P, look.get("ease", 1.6), axis=0, mode="nearest")[1:]])
        q = np.abs(P[:, 0]); most = J["l-shoulder"][0] - .050; soft = .030; t = np.maximum(q - (most - soft), 0); k = smooth(sh + .09, sh + .03, P[:, 1]); q = q - k * (t - soft * (1 - np.exp(-t / soft))); P[:, 0] = np.sign(P[:, 0]) * q    # inside the shoulder joint
        if look.get("wave"):    # from the chin on it falls in loose waves, neighbours together; finer steps there also round the bend at the shoulder
            j = n - 3; x = np.linspace(j, n + m - 1, look.get("wave_steps", 30)); D = sm(np.stack([PchipInterpolator(np.arange(n + m), P[:, i])(x) for i in range(3)], 1), look.get("wave_soft", 1.4), axis=0, mode="nearest"); D[0] = P[j]
            k = smooth(sk.C[1] - .07, sh - .02, D[:, 1])[:, None] * look["wave"]; f = 2 * np.pi * (sk.C[1] - D[:, 1]) / look.get("wave_long", .125) + look.get("wave_turn", 2.2) * u + .5 * side; o = D - [0, 0, zc]; o[:, 1] = 0; o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-6); s1 = np.cross([0, 1.0, 0], o)
            P = np.concatenate([P[:j], D + k * (o * (.5 + .5 * np.sin(f))[:, None] + s1 * (.8 * np.cos(f))[:, None])])
        return P
    ends = {}
    yn = sh + .03    # below the neck the hair lies on the back and the chest and goes with them, above it with the head
    for g, n in ((0, "hair"), (1, "hairl"), (-1, "hairr")):
        ys = np.linspace(yn, low, 20); az = np.full(20, 180.0 if g == 0 else g * 130.0); q = rb(az, ys) + .02
        ends[g] = chain(h, np.stack([np.sin(np.radians(az)) * q, ys, zc + np.cos(np.radians(az)) * q], 1), 2, n, "spine_03")
    H.W = [full(h, w) for w in H.W]

    def weights(P, side):
        q = P.reshape(-1, 3); x = np.clip((yn - q[:, 1]) / (yn - low), 0, 1); m = smooth(.02, .09, np.abs(q[:, 0]))[:, None]; W = full(h, ends[side](x)) * m + full(h, ends[0](x)) * (1 - m); k = smooth(y0 - .01, yn - .02, q[:, 1])[:, None]; return W * k + H.head(len(q)) * (1 - k)
    mid = lambda P: np.stack([0 * P[..., 0], np.minimum(P[..., 1], sk.C[1]), np.full(P.shape[:-1], .5 * (sk.C[2] + zc))], -1)
    for lift, L, n, a, z in ((look.get("lift", .0065), look.get("long", .22), 22, 0.0, 0.0), (.0025, look.get("long", .22) * .93, 12, .16, .4)):
        for side in (1, -1):
            U = np.linspace(a, 1, n) ** 1.45; P = np.stack([strand(u, side, lift, L * (1 - .16 * np.exp(-(u / .12) ** 2) + .02 * np.sin(31 * u))) for u in U]); w = np.linspace(0, 1, n) * 1.5 + z + .25 * (side < 0); w = 1 - np.abs(w % 2 - 1)
            H.sheet(P, CAP + .005 + (SHEET - CAP - .01) * w, weights(P, side), mid(P))
    t = np.linspace(0, 1, 20)[:, None]; d = slerp(fore, crown, t); half = look.get("part_w", .00045) * (1 + .3 * np.sin(t * 40)) * (1 - .5 * t); P = np.stack([sk.at(d, look.get("part_lift", .0042) * (1 - .9 * smooth(.6, .95, t[:, 0])) - look.get("part_sink", 0) * smooth(.62, .80, t[:, 0])) + half * [[g, 0, 0]] for g in (-1, 1)]); H.sheet(P, np.array([CAP - .0115, CAP - .0005]) if look.get("part_soft") else np.array([CAP - .006] * 2), full(h, H.head(40)), np.broadcast_to(sk.C, P.shape))
    # a few thin locks along the front edge and over the back
    for i in range(look.get("locks", 16)):
        side = 1 if i % 2 else -1; u = r.uniform(.14, .98); P = strand(u, side, look.get("lift", .0065) + r.uniform(.0002, .0012), look.get("long", .22) * r.uniform(.85, 1.06)); T = np.gradient(P, axis=0); N = P - mid(P); S = np.cross(T, N); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9)
        w = r.uniform(.004, .009); k = r.integers(4); cw = (1 - SHEET) / 4; H.sheet(np.stack([P - S * w, P + S * w]), SHEET + cw * (k + np.array([.04, .96])), weights(np.stack([P, P]), side), mid(np.stack([P, P])))
    return H


def tied(h, look):
    """A centre part, combed down over the temples to a small band low at the nape, then a tail or loose curls that lie on the neck. look["tail"]: "straight" or "curls"."""
    H = Sleek(h, h.skull); sk = H.sk; crown_up(sk, look); r = H.rng; ln = line(look["line"]); tie = look.get("tie", (180, -37)); td = direction(*map(np.float64, tie)); sm = nd.gaussian_filter1d; curls = look.get("tail") == "curls"; b = h.bvh()
    H.cap(ln, (0, 86), cols=112, rows=11, lift=.0012, ridge=.0008, k=57)    # brushed up from the nape, below the rest
    fore = direction(np.float64(0), np.float64(ln(0)) + .5); crown = direction(np.float64(180), np.float64(58)); fa, fe = np.array(look["front"], float).T; ft = np.r_[0, np.cumsum(np.hypot(np.diff(fa), np.diff(fe)))]; ft /= ft[-1]; FA, FE = PchipInterpolator(ft, fa), PchipInterpolator(ft, fe); T = sk.at(td[None], .008)[0]

    def strand(u, side, i, lift):
        x = np.linspace(0, 1, 15)[:, None]; top = slerp(fore, crown, u); bot = direction(np.float64(104 + 78 * u), np.float64(-17 - 6 * u)); w = np.exp(-(u / .17) ** 2); d = slerp(top, bot, x) * (1 - w) + direction(FA(x[:, 0]), FE(x[:, 0])) * w; d /= np.linalg.norm(d, axis=1, keepdims=True)
        e = slerp(d[-1], td, np.linspace(.14, .97, 7)[:, None]); d = np.concatenate([d, e]) * [side, 1, 1]; d = d + np.array([side * .012, 0, 0]) * (1 - smooth(0, .12, np.linspace(0, 1, 22)))[:, None] * (1 - .97 * smooth(.45, .80, u)); d = np.concatenate([d[:1], sm(d, 1.3, axis=0, mode="nearest")[1:]]); t = np.linspace(0, 1, 22)
        hgt = .0014 + lift * (.25 + .75 * smooth(0, .25, t)) * (.6 + .4 * smooth(.05, .35, u)) + look.get("full", .0055) * np.sin(np.pi * np.clip(t * 1.15, 0, 1)) * smooth(0, .3, u) - .002 * smooth(.8, 1, t); return sk.at(d, hgt + .0011 * np.sin(i * 2.4 + 3 * u) * smooth(.04, .25, t))    # neighbours lie higher and lower, so the strands show
    n = 34
    for side in (1, -1): U = np.linspace(0, 1, n) ** 1.2; P = np.stack([strand(u, side, i, .0048) for i, u in enumerate(U)]); w = np.linspace(0, 1, n) * 1.5 + .25 * (side < 0); H.sheet(P, CAP + .005 + (SHEET - CAP - .01) * (1 - np.abs(w % 2 - 1)), H.head(n * 22), np.broadcast_to(sk.C, P.shape), v1=.90)
    for i in range(30):    # single locks over them
        side = 1 if i % 2 else -1; P = strand(r.uniform(.02, .95), side, i, .0066 if look.get("full", 1) else .0054); S = np.cross(np.gradient(P, axis=0), P - sk.C); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9); w = r.uniform(.003, .007); k = int(r.integers(4)); cw = (1 - SHEET) / 4; H.sheet(np.stack([P - S * w, P + S * w]), SHEET + cw * (k + np.array([.04, .96])), H.head(44), np.broadcast_to(sk.C, (2, 22, 3)), v1=.85)
    t = np.linspace(0, 1, 20)[:, None]; d = slerp(fore, crown, t); half = look.get("part_w", .00045) * (1 - .5 * t); H.sheet(np.stack([sk.at(d, look.get("part_lift", .0042) * (1 - .9 * smooth(.6, .95, t[:, 0])) - look.get("part_sink", 0) * smooth(.62, .80, t[:, 0])) + half * [[g, 0, 0]] for g in (-1, 1)]), np.array([CAP - .0115, CAP - .0005]) if look.get("part_soft") else np.array([CAP - .006] * 2), H.head(40), np.broadcast_to(sk.C, (2, 20, 3)))
    # the tail lies on the neck and the collar
    long = .105 if curls else .150; q = np.linspace(0, 1, 12); ys = T[1] - long * q; back = []
    for y in ys: a = b.ray_cast((0, y, -1), (0, 0, 1))[0]; back.append(T[2] if a is None else a[2])
    zs = np.minimum(np.minimum.accumulate(np.array(back))[::1], T[2] + .02) - np.interp(q, [0, .15, .5, 1], [.004, .014, .024, .024] if curls else [.004, .013, .020, .019]) - .008 * smooth(.45, .8, q); zs[0] = T[2] - .002; core = PchipInterpolator(q, np.stack([0 * q, ys, sm(zs, .8, mode="nearest")], 1)); wt = chain(h, core(np.linspace(0, 1, 30)), 2); H.W = [full(h, w) for w in H.W]; X = np.array([1.0, 0, 0]); m = 18 if curls else 22
    for i in range(m):
        a = 2 * np.pi * i / m + r.uniform(-.1, .1); q = np.linspace(0, r.uniform(.75, 1.0) if curls else r.uniform(.86, 1.0), 38 if curls else 11); c = core(q); ring = (.4, .75, 1.0)[i % 3]; out = X * np.cos(a) + np.array([0, 0, .62]) * np.sin(a); wide = np.interp(q, [0, .10, .5, 1], [.006, .011, .027, .031] if curls else [.006, .011, .020, .015])
        P = c + out * (wide * ring)[:, None]; w = .0072 if curls else .0125; N = out + .25 * np.array([0, 1.0, 0])
        if curls: z = q * r.uniform(17, 21) * (1 if i % 2 else -1) + r.uniform(0, 6); g = smooth(.06, .25, q)[:, None] * r.uniform(.0060, .0075); o = out / np.linalg.norm(out); s1 = np.cross(o, [0, 1.0, 0]); turn = o * np.sin(z)[:, None] + s1 * np.cos(z)[:, None]; P = P + g * turn; N = turn + .15 * o
        S = np.cross(np.gradient(P, axis=0), N); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9); w = w * (1 - .5 * smooth(.7, 1.0, q / q[-1]))[:, None]; j = int(r.integers(4)); cw = (1 - SHEET) / 4; W = full(h, wt(q)); b2 = .8 * smooth(.15, .75, q)[:, None]; W = W * (1 - b2); W[:, h.names.index("spine_03")] += b2[:, 0]; H.sheet(np.stack([P - S * w, P + S * w]), SHEET + cw * (j + np.array([.06, .94])), np.concatenate([W, W]), np.stack([c, c]))
    # a few loose hairs at the temples
    for side in (1, -1) if look.get("loose_front") else ():
        for az, el, L, z0 in ((60, 9, .085, 0), (66, 6, .062, 1.4)):
            q = np.linspace(0, 1, 12); a = sk.at(direction(np.float64(side * az), np.float64(el))[None], .004)[0]; P = a + np.stack([side * (.010 * q + .003 * np.sin(q * 8 + z0)), -L * q, .006 * np.sin(q * 5 + z0)], 1); S = np.array([[0, 0, 1.0]]) * .0028 * (1 - .6 * q[:, None]); H.sheet(np.stack([P - S, P + S]), SHEET + (1 - SHEET) / 4 * np.array([.1, .9]), full(h, H.head(24)), np.broadcast_to(sk.C, (2, 12, 3)))
    # the band
    a = np.linspace(0, 2 * np.pi, 15)[:-1]; b = np.linspace(0, 2 * np.pi, 7)[:-1]; ax = core(.05, 1); ax /= np.linalg.norm(ax); s2 = np.cross(ax, X); c0 = core(.05)
    H.band = (np.array([c0 + (X * np.cos(p) + s2 * np.sin(p)) * (.0125 + .0045 * np.cos(q)) + ax * .006 * np.sin(q) for p in a for q in b]), geo.grid(14, 6, True) + [[13 * 6 + j, 13 * 6 + (j + 1) % 6, (j + 1) % 6, j] for j in range(6)])
    return H


ROWS = np.array([-1, -.95, -.5, 0, .5, .95, 1])    # across the band, the outermost dip into the hair


def headband(h, H, look):
    """A wide smooth band over the hair, from under it behind the ears over the top of the head."""
    from mathutils.bvhtree import BVHTree
    sk = h.skull; b = BVHTree.FromPolygons(np.concatenate(H.V).tolist(), H.F); up = direction(np.float64(0), np.float64(look.get("band_top", 72))); n, m = 61, 7; th = np.linspace(-95, 95, n); E = np.zeros((n, m, 3)); R = np.zeros((n, m))
    for i, t in enumerate(th):
        a = np.radians(t); X = direction(np.float64((90 + 20 * smooth(0, 50, abs(t))) * (1 if t >= 0 else -1)), np.float64(-14)); d = np.cos(a) * up + np.sin(abs(a)) * X; d /= np.linalg.norm(d); wide = np.radians(np.interp(abs(t), [0, 60, 95], look.get("band_w", [16, 14, 8])))
        ahead = np.array([0, 0, 1.0]); ahead = ahead - d * (ahead @ d); ahead /= np.linalg.norm(ahead)
        for j, y in enumerate(ROWS):
            e = d * np.cos(y * wide) + ahead * np.sin(y * wide); q = b.ray_cast((sk.C + e * .3).tolist(), (-e).tolist(), .3)[0]; r = sk.rad(e[None])[0]; E[i, j] = e; R[i, j] = max(r + .003, 0 if q is None else min(np.linalg.norm(np.array(q) - sk.C), r + .016))
    under = smooth(72, 90, np.abs(th))[:, None]; rs = sk.rad(E.reshape(-1, 3)).reshape(n, m); R = nd.maximum_filter(R, (3, 3)); R = nd.gaussian_filter(R, (3, 1)) + look.get("band_up", .0014); R = R * (1 - under) + (rs + .0016) * under
    y = ROWS; R = R + .0006 * (1 - y ** 4) - .0060 * (np.abs(y) == 1) * (1 - under); V = (sk.C + E * R[..., None]).reshape(-1, 3); U = np.stack(np.meshgrid(np.linspace(0, 1, n), (y + 1) / 2, indexing="ij"), -1).reshape(-1, 2); F = geo.grid(n, m); f = F[len(F) // 2]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - sk.C) < 0: F = [q[::-1] for q in F]
    W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1; y, x = np.mgrid[0:256, 0:1024] / np.array([256, 1024]).reshape(2, 1, 1)
    c = np.ones((256, 1024, 3)) * rgb(look.get("band", "f4f1ea")) * (1 + .02 * noise(np.stack([x * 160, y * 40, 0 * x], -1), 2) - .10 * smooth(.09, .0, np.minimum(y, 1 - y)))[..., None]
    c = mix(c, rgb(look["col"][1]) * .8, np.maximum(smooth(96, 98, np.abs(x * 200 - 100)), smooth(90, 94, np.abs(x * 200 - 100)) * smooth(.34, .26, y)))    # the ends disappear in the hair
    for at, k in ((.34, .10), (.63, .07)): e = y - at - .05 * np.sin(x * 7 + at * 9) - .03 * np.sin(x * 17); c = c * (1 - k * np.exp(-(e / .035) ** 2) + .5 * k * np.exp(-((e - .06) / .05) ** 2))[..., None]    # soft folds
    return Part("band", V, F, [U[q] for q in F], W, {}, dict(color=np.clip(c, 0, 1), rough=.8, double=True))
