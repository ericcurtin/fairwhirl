# SPDX-License-Identifier: Apache-2.0
"""Fair hair in soft loose waves: fine combed sheets from the hairline and a side part, gathered in bundles that fall together."""
import numpy as np
from scipy import ndimage as nd
from scipy.interpolate import CubicSpline, PchipInterpolator
import geo
from hair import angles, chain, direction, line, slerp
from hair_b import CAP, SHEET, Sleek, crown_up, full
from paint import *
from skin import Part


def picture(look, size=1024):
    """Colour, cut-out and normals: closed hair, hair with thin ends, four fine locks. Roots at the top. Every strand has its own tone of gold."""
    S = size; r = np.random.default_rng(look.get("seed", 1)); v, u = np.mgrid[0:S, 0:S] / S; tones = [rgb(c) for c in look["tones"]]
    def streaks(a, b): n = nd.zoom(nd.gaussian_filter(r.normal(size=(S // 16, S)), (a * S / 32768, b * S / 1024), mode=("nearest", "wrap")), (16, 1), order=1); return n / n.std()
    fine, lock, wide = streaks(300, .55), streaks(420, 3.2), streaks(700, 15); k = look.get("streak", 1)
    q = np.clip(.46 + k * (.12 * fine + .08 * lock + .07 * wide) + look.get("tip", .12) * smooth(.35, 1.0, v), 0, 1); at = np.linspace(0, 1, len(tones)); c = np.stack([np.interp(q, at, [t[i] for t in tones]) for i in range(3)], -1)
    c = mix(c, np.clip(tones[-1] * 1.12, 0, 1), look.get("sheen", .3) * np.exp(-((v - .15 - .014 * lock) / .055) ** 2) * smooth(.25, .75, q))    # the silky band where the head turns
    c = mix(c, rgb(look["roots"]) * (.80 + .45 * q[..., None]), look.get("root", .7) * smooth(look.get("root_to", .17), .0, v - .020 * lock - .012 * fine) * (1 - .35 * smooth(.45, .8, q)))
    c = mix(c, mix(rgb(look["roots"]), tones[2], np.clip(look.get("cap_mix", .60) + .05 * fine, 0, 1)), smooth(CAP + .002, CAP - .004, u) * look.get("cap_calm", .75))    # the lowest layer: calm, in the shade of the rest
    a = np.ones((S, S)); one = lambda b: (lambda w: w / w.std())(nd.gaussian_filter1d(r.normal(size=S), b * S / 1024, mode="wrap")); w, w2 = one(7), one(1.1)
    m = (u > CAP) & (u < SHEET); w3 = nd.gaussian_filter1d(w2, look["end_fine"] * S / 1024, mode="wrap") if "end_fine" in look else w2; w3 = w3 / w3.std(); a[m] = (v < .90 - look.get("ragged", 1) * (.035 * w + .050 * np.abs(w3))[None])[m] & (v > look.get("root_gap", 1) * (.003 + .007 * np.abs(w2))[None])[m]
    n = 4; cw = (1 - SHEET) / n
    for i in range(n): x = (u - SHEET - i * cw) / cw; m = (x >= 0) & (x < 1); half = .43 * smooth(-.03, .12, v) * (1 - .85 * smooth(.35, 1.0, v)) + .05 * w2; a[m] = (np.abs(x - .5 - .06 * np.sin(v * 5 + i)) < half)[m]
    e = (u < CAP) & (v < .04); a[e] = (v > .008 + .012 * np.abs(w2))[e]
    g = .5 * fine + .8 * lock + .5 * wide; gx = np.gradient(g, axis=1) * S / 1024; N = np.stack([-gx * look.get("comb", .16), 0 * gx, np.ones_like(g)], -1); N /= np.linalg.norm(N, axis=-1, keepdims=True)
    return np.clip(c, 0, 1), a.astype(float), N * .5 + .5


class Silk(Sleek):
    def sheet(s, P, u, W, C, v1=1.0):
        n, m = P.shape[:2]; V = P.reshape(-1, 3); c = C.reshape(-1, 3); F = np.array(geo.grid(n, m)); q = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
        if ((q * (V[F[:, 0]] - c[F[:, 0]])).sum(1) < 0).mean() > .5: F = F[:, ::-1]
        l = np.concatenate([np.zeros((n, 1)), np.cumsum(np.linalg.norm(np.diff(P, axis=1), axis=2), 1)], 1); UV = np.stack([np.repeat(u[:, None], m, 1), .998 - l / l[:, -1:] * .99 * v1], -1).reshape(-1, 2)
        s._add(V, [list(f) for f in F], [UV[f] for f in F], W, c)

    def part(s, look, name="hair"):
        c, a, n = picture(look, look.get("size", 1024)); V = np.concatenate(s.V); k = look.get("round", .35); o = V - np.concatenate(s.C); o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-6)
        N = geo.vnormals(V, s.F); k = k * (lambda t, e: t + e * (1 - t))(smooth(-.3, .5, (N * o).sum(1, keepdims=True)), look.get("turned", 0)); N = N * (1 - k) + o * k; N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-6)    # a sheet that turns in to the face keeps its own light
        p = Part(name, V, s.F, s.U, np.concatenate(s.W), {}, dict(color=c, alpha=a, normal=n, normal_k=look.get("comb_k", .7), rough=look.get("rough", .45), double=look.get("double", True), cut=.5)); p.n = N
        return p


# The hair leaves the face open: least angle from the middle for each height
OPEN = [-40, -20, -8, 4, 14, 26, 36, 46], [37, 38, 38, 39, 38, 34, 24, 12]


def uncross(P, least=.4, times=6):
    """Neighbour lines (lines, rows, 3) keep their order and a least distance, so a sheet never folds back over itself."""
    want = nd.gaussian_filter1d(np.diff(P, axis=0), 3.0, axis=0, mode="nearest"); l = np.maximum(np.linalg.norm(want, axis=2, keepdims=True), 1e-6); want = want / l; P = P.copy()
    for _ in range(times):
        for odd in (0, 1):
            a, b = P[odd:-1:2], P[odd + 1::2]; w, n = want[odd::2], l[odd::2]; push = np.maximum(least * n - ((b - a) * w).sum(2, keepdims=True), 0) * w * .5
            P[odd:-1:2] = a - push; P[odd + 1::2] = b + push
    return P


def silk_waves(h, look):
    H = Silk(h, h.skull); sk = H.sk; crown_up(sk, look); r = H.rng; J = h.J; eye = sk.eye[1]; neck = J["neck"]; sh = J["l-shoulder"][1]; ln = line(look["line"]); b = h.bvh(); part = look.get("part", 13); long = look.get("long", .25)
    H.cap(ln, look.get("pole", (180, 58)), cols=96, rows=12, lift=look.get("cap_lift", .0012), ridge=0, k=31, puff=.001)
    low = neck[1] - long; y0 = sk.C[1] - .012; zc = .5 * (neck[2] + J["spine-3"][2]); sm = lambda q, z: np.concatenate([q[:1], nd.gaussian_filter1d(q, z, axis=0, mode="nearest")[1:]])

    def body(az, y):    # how far the chest or the back is from the middle
        d = np.array([np.sin(np.radians(az)), 0, np.cos(np.radians(az))]); c = np.array([0, y, zc]); q = b.ray_cast((c + d * .6).tolist(), (-d).tolist(), .6)[0]
        return .10 if q is None else float(np.linalg.norm(np.array(q) - c))
    ga = np.arange(-180, 181, 12.0); gy = np.linspace(low - .08, neck[1] + .02, 15); R = nd.gaussian_filter(np.array([[min(body(a, y), .185) for a in ga] for y in gy]), (.8, .8), mode=("nearest", "wrap"))
    rb = lambda a, y: nd.map_coordinates(R, [np.clip((y - gy[0]) / (gy[1] - gy[0]), 0, 14), ((a + 180) % 360) / 12], order=1, mode="nearest")
    crown = direction(np.float64(182), np.float64(look.get("crown_at", 56))); fore = direction(np.float64(part), np.float64(ln(part)) + .5); on_part = lambda u: slerp(fore, crown, u); BACK = look.get("back", .55); VOL = look.get("root_lift", .0085)

    def along(side):    # from the part along the hairline to the temple and down in front of the ear
        a = np.concatenate([np.linspace(part * side, look.get("edge_to", 52), 24), look.get("edge_az", (51, 52, 52, 51))]); rise = look.get("part_rise", (0, 0, 9)); e = np.concatenate([ln(np.abs(a[:24])) - .7 + rise[side < 0] * np.exp(-((a[:24] - part * side) / rise[2]) ** 2), [5, -1, -6, -10]]); d = direction(a * side, e); l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(d, axis=0), axis=1))]; return lambda x: np.array([np.interp(x * l[-1], l, d[:, i]) for i in range(3)])
    EDGE = {1: along(1), -1: along(-1)}

    def strand(top, side, ear, L, lift, end, front=False, up=1.0, back=1.0, ph=0.0, amp=1.0, bump=0.0, near=0.0, shift=0.0, root=.0012, hug=None, edge=0.0, rows=None, full=1.0):
        rows = rows or look.get("rows", 58)
        """One line of hair from its root over the ear at azimuth `ear` to its end. bump: how high it lies in its bundle, shift: how far it is drawn to the middle of it."""
        nt = 40; d1 = direction(np.float64(side * ear), np.float64(-10)); via = slerp(top, d1, .38) + back * BACK * np.array([0, .55, -.60]); via /= np.linalg.norm(via); P, Q = [], []
        for x in np.linspace(0, 1, nt):
            d = slerp(slerp(top, via, x), slerp(via, d1, x), x); a, e = (float(q) for q in angles(d)); lim = np.interp(e, *OPEN) - near
            if abs(a) < lim and e < 50 and x > .02: a = side * (abs(a) + (lim - abs(a)) * smooth(.0, .3, x)); d = direction(np.float64(a), np.float64(e))
            if hug is not None and e < 40 and abs(a) > lim + hug: a = side * (abs(a) + (lim + hug - abs(a)) * smooth(40, 28, e)); d = direction(np.float64(a), np.float64(e))    # lies on along the face
            if edge: d = slerp(d, EDGE[side](x), edge); a, e = (float(q) for q in angles(d))
            hgt = root + lift * smooth(0, look.get("rise", .22), x) + up * VOL * smooth(-.02, .16, x) * (1 - .62 * smooth(.25, .95, x)) + .007 * np.exp(-((a * side - 92) / 16) ** 2) * smooth(18, 2, e); P.append(sk.at(d[None], hgt)[0]); Q.append(d)
        p = P[-1]; rh = np.hypot(p[0], p[2] - zc); ah = np.degrees(np.arctan2(p[0], p[2] - zc)); ys = np.linspace(p[1], neck[1] - L, 48)[1:]; g = smooth(p[1], sh + .035, ys); az = ah + ((side * end - ah + 180) % 360 - 180) * g
        on = rb(az, ys) + (look.get("fall_clear", .013) if front else look.get("clear", .019)) + lift * .8; rad = rh * (1 - g) + on * g + look.get("body", .016) * full * np.sin(np.pi * np.clip((p[1] - ys) / .19, 0, 1)); rad = np.maximum(rad, (on - .003) * smooth(sh + .09, sh + .03, ys))
        P += list(np.stack([np.sin(np.radians(az)) * rad, ys, zc + np.cos(np.radians(az)) * rad], 1)); Q += list(np.stack([np.sin(np.radians(az)), .1 + 0 * az, np.cos(np.radians(az))], 1)); P, N = sm(np.array(P), 3.2), sm(np.array(Q), 4.0)
        N /= np.linalg.norm(N, axis=1, keepdims=True); T = np.gradient(P, axis=0); S = np.cross(T, N); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9); y = P[:, 1]
        g = (smooth(eye + look.get("wave_top", .0), eye - .11, y) * amp * (1 - .75 * smooth(150, 176, ear)) * look.get("wave", 1) * (1 - front * look.get("fall_calm", 0) * smooth(sh + .02, low, y)))[:, None]; z = ((eye - y) * look.get("freq", 38) + ph + look.get("side_ph", (.6, -.6))[side < 0])[:, None]; k = smooth(eye + .05, eye - .10, y)[:, None]
        P = P + g * (S * .0125 * np.sin(z) + N * .0085 * (1 + np.cos(z))) + k * (N * bump * (1 - .5 * smooth(160, 178, ear)) + S * shift * (.35 + .65 * smooth(sh + .10, low, y)[:, None]))
        l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; x = np.linspace(0, 1, rows); x = (x - .10 * np.sin(np.pi * x)) * l[-1]; P = np.stack([np.interp(x, l, sm(P, look.get("fall_smooth", 1.4) if front else 1.4)[:, i]) for i in range(3)], 1)
        # the ends stay inside the shoulder joint, so a raised arm does not go through them
        q = np.abs(P[:, 0]); most = J["l-shoulder"][0] - (.050 if front else .066); soft = .035; t = np.maximum(q - (most - soft), 0); k = smooth(sh + .09, sh + .03, P[:, 1]); q2 = q - k * (t - soft * (1 - np.exp(-t / soft)))
        P[:, 0] = np.sign(P[:, 0]) * q2; a = np.degrees(np.arctan2(P[:, 0], P[:, 2] - zc)); rad = np.hypot(P[:, 0], P[:, 2] - zc); add = np.maximum(rb(a, P[:, 1]) + .008 - rad, 0) * (q - q2 > .002) * k; P[:, 2] += np.sign(P[:, 2] - zc) * add
        return P
    runs = []

    def tips(x):
        """The end of the fall in a few points of their own length, not in one."""
        n, d = look.get("fall_tips", (1, 0)); return 1 - d * abs(2 * ((x * n) % 1) - 1) ** 1.5 * (.7 + .3 * np.cos(5 * x))

    def bundles(n, each, deep, draw):
        """For n lines side by side: height in the bundle, pull to its middle, its own phase and length."""
        out = np.zeros((n, 4)); i = 0
        while i < n:
            m = min(int(r.integers(each - 1, each + 2)), n - i); m = n - i if n - i - m < 3 else m; x = np.linspace(-1, 1, m); out[i:i + m] = np.stack([deep * (1 - x * x) - .3 * deep, -draw * x, np.full(m, r.normal(0, look.get("loose", .16))), np.full(m, r.uniform(.90, 1.04)) - .05 * x * x], 1); i += m
        out[:, 2:] = nd.gaussian_filter1d(out[:, 2:], 1.2, axis=0, mode="nearest"); return out

    def wide(n, k=1.5, z=0.0):
        w = np.linspace(0, 1, n) * k + z
        for f in range(int(np.ceil(w[0])), int(w[-1]) + 1): w[np.abs(w - f).argmin()] = f    # the picture turns back at a line, not between two
        w = 1 - np.abs(w % 2 - 1); return CAP + .005 + (SHEET - CAP - .01) * w
    turn = look.get("turn", 1.6); D = look.get("deep", .0045); far = lambda ear: np.interp(ear, [70, 100, 180], look.get("ends", (131, 145, 180)))
    for side in (1, -1):
        # the lowest layer, from the part
        m = 16; B = bundles(m, 5, D * .8, .004); P = []
        for i in range(m): u = (i + 1) / m; q = B[i]; ear = 80 + 104 * u; P.append(strand(on_part(u), side, ear, long * .92 * q[3], look.get("low_lift", .002), far(ear), up=.3, ph=turn * (ear - 72) / 106 + q[2], bump=q[0], shift=q[1], back=.9 - .5 * u))
        runs.append((np.stack(P), wide(m, 1.4, .3 * (side < 0)), side, False))
        # from the part over the crown, down behind the shoulder
        n = look.get("over", 44); B = bundles(n, 5, D, .006); P = []
        for i in range(n): u = .15 + .85 * (i / (n - 1)) ** 1.2; q = B[i]; ear = 74 + 107 * u; P.append(strand(on_part(u), side, ear, long * q[3], .0110 - .0085 * smooth(*look.get("over_low", (.23, .15)), u), far(ear), ph=turn * u + q[2], bump=q[0], shift=q[1], root=.0040 - .0015 * smooth(look.get("over_low", (.26, 0))[0], look.get("over_low", (0, .15))[1], u), up=1 - .35 * u - .3 * smooth(.75, 1, u), back=1 - .7 * u, amp=look.get("over_amp", 1.0)))
        runs.append((np.stack(P), wide(n, 3, .4 + .3 * (side < 0)), side, False))
        # the fall beside the face, in front of the shoulder
        n = look.get("falls", 38); B = bundles(n, look.get("fall_each", 5), look.get("fall_deep", D * .7), look.get("fall_draw", .004)); P = []; f0 = look.get("fall_ear", 48); f1, p1 = look.get("fall_to", (84, .19)); a0, a1 = look.get("fall", ((47, 62), (44, 60)))[side < 0]; L = look.get("fall_long", (.86, .90))[side < 0]
        if "front_locks" in look: B[:4, 1:] = B[4, 1:]    # the inner edge runs smooth, without folding over
        for i in range(n):
            x = i / (n - 1); q = B[i]; k = smooth(0, .4, x)    # the first ones lie on the skin along the hairline, so the edge grows out of it
            P.append(strand(on_part(.002 + p1 * x), side, f0 + (f1 - f0) * x, long * L * q[3] * (1 - (look.get("fall_taper", 0) if x > .45 else look.get("fall_taper_in", look.get("fall_taper", 0))) * abs(2 * x - .9) ** 1.6) * tips(x), .0010 + .0135 * k - look.get("fall_edge", (.0125, .80))[0] * smooth(look.get("fall_edge", (.0125, .80))[1], 1, x), a0 + (a1 - a0) * x, True, back=.35 + .5 * x, ph=turn * .1 * x + q[2], bump=q[0] * (.3 + .7 * k), shift=q[1] * k, root=.0010 + .0035 * k - (.0015 * smooth(look["fall_edge"][1], 1, x) if "fall_edge" in look else .0025 * smooth(.72, 1, x)), amp=look.get("fall_amp", 1.0), full=look.get("fall_body", 1) + (1 - look.get("fall_body", 1)) * x, hug=1 + 60 * x ** 1.3, edge=float(np.clip(1 - x / .55, 0, 1)) ** 1.1, near=look.get("near", 3) * (1 - x) ** 1.5, up=.12 + .88 * k))
        runs.append((np.stack(P), wide(n, look.get("fall_k", 1.6), .1 + .5 * (side < 0)), side, True))
    # fine locks over them, and a few that have come loose
    for i in range(look.get("locks", 44)):
        side = 1 if i % 2 else -1; front = i % 5 == 0; u = r.uniform(.01, .16) if front else r.uniform(.03, .97); ear = 62 + 100 * u if front else 74 + 104 * u; a0, a1 = look.get("fall", ((47, 62), (44, 60)))[side < 0]
        P = strand(on_part(u), side, ear, long * r.uniform(.70, 1.04), .0155 if front else .0125, a0 + (a1 - a0) * u / .17 if front else far(ear), front, ph=turn * u + r.normal(0, .35), amp=1.1, up=1 - .5 * u, back=.45 if front else 1 - .7 * u, bump=D, root=.0045)
        C = np.stack([0 * P[:, 0], np.minimum(P[:, 1], sk.C[1]), np.full(len(P), .5 * (sk.C[2] + zc))], 1); S = np.cross(np.gradient(P, axis=0), P - C); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9); w = r.uniform(.004, .009); cw = (1 - SHEET) / 4
        runs.append((np.stack([P - S * w, P + S * w]), SHEET + cw * (int(r.integers(4)) + np.array([.04, .96])), side, front))
    # single loose strands that frame the face: each a narrow wisp with its own length and bend
    for i in range(look.get("wisps", 0)):
        side = 1 if i % 2 else -1; x = (i // 2 + r.uniform(.2, .8)) / (look["wisps"] / 2); a0, a1 = look.get("fall", ((47, 62), (44, 60)))[side < 0]
        P = strand(on_part(.012 + .11 * x), side, look.get("fall_ear", 48) + 2 + 12 * x, long * r.uniform(.25, .72), .0125 + .003 * x, a0 - 3 + 8 * x, True, ph=turn * .1 * x + r.normal(0, .7), amp=r.uniform(.8, 1.5), up=.9, back=.38, near=look.get("wisp_near", (4, 11))[0] + (look.get("wisp_near", (4, 11))[1] - look.get("wisp_near", (4, 11))[0]) * r.random(), bump=D, root=.004, hug=8 + 20 * x)
        for _ in range(6):    # never through the skin
            for j, p in enumerate(P):
                c, n = (np.array(q) for q in b.find_nearest(p.tolist())[:2]); out = float((p - c) @ n); P[j] = p + n * max(.008 - out, 0) if p[1] < sk.C[1] + .09 else p
            P = np.concatenate([P[:1], nd.gaussian_filter1d(P, 1.5, axis=0, mode="nearest")[1:]])
        C = np.stack([0 * P[:, 0], np.minimum(P[:, 1], sk.C[1]), np.full(len(P), .5 * (sk.C[2] + zc))], 1); S = np.cross(np.gradient(P, axis=0), P - C); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9); t = np.linspace(0, 1, len(P))[:, None]; w = r.uniform(*look.get("wisp_w", (.0018, .0042))) * (1 - .6 * t ** 2) * smooth(.22, .42, t); cw = (1 - SHEET) / 4
        j = int(.22 * len(P)); runs.append((np.stack([P - S * w, P + S * w])[:, j:], SHEET + cw * (int(r.integers(4)) + np.array([.04, .96])), side, True))
    ends = {}
    for g, n in ((0, "hair"), (1, "hairl"), (-1, "hairr")):
        ys = np.linspace(y0, low, 20); a0 = 180 if g == 0 else g * 90; a1 = 180 if g == 0 else g * 125; t = smooth(y0, sh, ys); az = a0 + (a1 - a0) * t; q = np.maximum(.100 * (1 - t) + (rb(az, ys) + .02) * t, .085)
        ends[g] = chain(h, np.stack([np.sin(np.radians(az)) * q, ys, zc + np.cos(np.radians(az)) * q], 1), 4, n)
    def front_lock(P, side, at, half, far, ph, lift, u0):
        """A lock of its own that lies on the front fall P: where across the fall, how wide, how far down it goes, its wave, how high it lies, its place in the picture."""
        n, m = P.shape[:2]; t = np.linspace(0, 1, look.get("lock_rows", 36)); row = (.02 + (far - .02) * t) * (m - 1); g = smooth(.30, .60, t); w = (.06 + .94 * smooth(.03, .34, t)) * (1 - .88 * smooth(.50, 1, t) ** 1.3)
        mid = np.clip(at + .060 * g * np.sin(7.5 * t + ph + .8 * (side < 0)), half * w + .01, .99 - half * w) * (n - 1); i = np.clip(np.floor(row).astype(int), 0, m - 2); f = (row - i)[:, None]; L = P[:, i] * (1 - f) + P[:, i + 1] * f; O = []
        C = np.stack([0 * t, np.minimum(L[n // 2, :, 1], sk.C[1]), 0 * t + .5 * (sk.C[2] + zc)], 1)
        for x in (-1, -.36, .36, 1):
            c = mid + x * half * w * (n - 1); j = np.clip(np.floor(c).astype(int), 0, n - 2); e = (c - j)[:, None]; k = np.arange(len(t)); p = L[j, k] * (1 - e) + L[j + 1, k] * e; N = p - C; N /= np.linalg.norm(N, axis=1, keepdims=True)
            O.append(p + N * (((lift + .0095 + .006 * g * (1 + np.sin(9 * t + ph)) * .5) * (.35 + .65 * w)) * smooth(.0, .22, t) * (1 - x * x) ** .8 * (1 - .80 * smooth(.72, .97, t)) + .0006 - .0030 * smooth(.16, .02, t) - .0026 * abs(x) ** 3 * smooth(.10, .30, t) * (1 - .8 * smooth(.72, .97, t)))[:, None])
        O = nd.gaussian_filter1d(np.stack(O), 1.0, axis=1, mode="nearest"); return O, CAP + .01 + (SHEET - CAP - .02) * (u0 + np.array([0, .32, .68, 1]) * look.get("lock_wide", .22)), side, True
    H.W = [full(h, w) for w in H.W]; chest, nape = (np.eye(len(h.names))[h.names.index(j)] for j in ("spine_03", "neck_01"))

    def lies(W, y, front):
        """What lies on the back or the chest goes with it, not through it, when the head turns or the body bends. look["chest"]: how much of it, behind and in front."""
        most = look.get("chest", (0, 0))[front]; d = .02 * front; k = (most * smooth(sh + .10 - d, sh - d, y))[:, None]; m = (most * smooth(sh + .22 - d, sh + .10 - d, y))[:, None] 
        q = .95 * W.max(1, keepdims=True); m = np.minimum(m, q / (1 + q)) * (1 - k)    # never the neck most of all: the game would take the hair for a thick neck
        return W * (1 - k - m) + chest * k + nape * m
    over = runs
    for P, u, side, front in over:
        if len(P) > 4: P = uncross(P)
        if "flow" in look: P = P + (nd.gaussian_filter1d(P, look["flow"], axis=1, mode="nearest") - P) * smooth(.12, .30, np.linspace(0, 1, P.shape[1]))[None, :, None]    # a bend is round, not a corner
        if front and len(P) > 4 and "front_locks" in look:    # the inner edge turns in, so its back is never seen
            k = smooth(eye - .002, eye - .018, P[2, :, 1])[:, None]; d = nd.gaussian_filter1d(P[3] - P[2], 3.0, axis=0, mode="nearest"); d = np.stack([-side * np.clip(side * d[:, 0] * .5, .0010, .0020), 0 * d[:, 1], -np.clip(d[:, 2] * .5, .0012, .0024)], 1)
            for i in (1, 0): P[i] = P[i] * (1 - k) + (P[2] + d * (2 - i) ** 1.3) * k
        if front and len(P) > 4 and "edge_out" in look:    # the edge beside the face lies on the cheek, not in it
            n = look["edge_out"]; low_at = sk.C[1] - .075; E = P[:n].copy()

            def skin_at(p):
                if not look.get("edge_ray"): return (np.array(w) for w in b.find_nearest(p.tolist())[:2])
                d = np.array([p[0], 0, p[2] - zc]); d /= np.linalg.norm(d); return (np.array(w) for w in b.ray_cast((np.array([0, p[1], zc]) + .3 * d).tolist(), (-d).tolist())[:2])    # seen from outside: a line in the head must not take the eye socket for the skin
            for _ in range(5):
                for i in range(n):
                    for j, p in enumerate(E[i]):
                        if low_at < p[1] and j > 3:
                            c, m2 = skin_at(p); E[i, j] = p + m2 * max(.0022 + .0006 * i - float((p - c) @ m2), 0) * min((j - 3) / 5, 1)
                E = np.concatenate([E[:, :1], nd.gaussian_filter1d(E, 1.6, axis=1, mode="nearest")[:, 1:]], 1)
            P[:n] = E
        if front and len(P) > 4 and "front_locks" in look: over += [front_lock(P, side, *o) for o in look["front_locks"]]
        q = P.reshape(-1, 3); x = np.clip((y0 - q[:, 1]) / (y0 - low), 0, 1); m = 1 if front else smooth(.02, .09, np.abs(q[:, 0]))[:, None]
        H.sheet(P, u, lies(full(h, ends[side](x)) * m + full(h, ends[0](x)) * (1 - m), q[:, 1], front), np.stack([0 * P[..., 0], np.minimum(P[..., 1], sk.C[1]), np.full(P.shape[:-1], .5 * (sk.C[2] + zc))], -1))
    return H


def silk_tail(h, look):
    """The same hair combed back to a high band: closed sheets of strands from the hairline, a full tail in soft waves, a few fine locks at the temples."""
    H = Silk(h, h.skull); sk = H.sk; r = H.rng; ln = line(look["line"]); tie = (180, 38); td = direction(*map(np.float64, tie)); k = h.st["head"]; head = h.names.index("head"); sm = nd.gaussian_filter1d
    H.cap(ln, tie, cols=96, rows=12, lift=look.get("cap_lift", .0012), ridge=0, k=31, stop=.97)
    T = sk.at(td[None], .012)[0]; ctl = T + np.array([(0, 0, 0), (0, .028, -.046), (0, .012, -.100), (0, -.070, -.140), (0, -.17, -.144), (0, -.26, -.122), (0, -.33, -.130)]) * k * .82
    ts = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ctl, axis=0), axis=1))]; core = CubicSpline(ts / ts[-1], ctl); wt = chain(h, core(np.linspace(0, 1, 40)), 4); H.W = [full(h, w) for w in H.W]
    on_head = lambda n: np.eye(len(h.names))[np.full(n, head)]

    def wide(n, k, z=0.0):
        w = np.linspace(0, 1, n) * k + z
        for f in range(int(np.ceil(w[0])), int(w[-1]) + 1): w[np.abs(w - f).argmin()] = f
        return CAP + .005 + (SHEET - CAP - .01) * (1 - np.abs(w % 2 - 1))

    def bundles(n, each, deep, draw):
        out = np.zeros((n, 4)); i = 0
        while i < n:
            m = min(int(r.integers(each - 1, each + 2)), n - i); m = n - i if n - i - m < 3 else m; x = np.linspace(-1, 1, m); out[i:i + m] = np.stack([deep * (1 - x * x) - .3 * deep, -draw * x, np.full(m, r.normal(0, .25)), np.full(m, r.uniform(.90, 1.0)) - .04 * x * x], 1); i += m
        out[:, 2:] = sm(out[:, 2:], 1.2, axis=0, mode="nearest"); out[-1] = out[0]; return out
    # combed from the hairline to the band, the seam at the nape
    a = np.linspace(-180, 180, 721); q = direction(a, ln(np.abs(a))); l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
    for x0, lift, n, turns, seed in ((0, .0042, 112, 8, .2), (.06, .0088, 124, 9, .6)):
        B = bundles(n, 6, .0022, .0); az = np.interp(np.linspace(0, l[-1], n), l, a); P = []
        for i in range(n):
            s0 = direction(np.float64(az[i]), np.float64(ln(abs(az[i]))) - .5); q = x0 + (.975 - x0) * np.linspace(0, 1, 23) ** 1.15; d = slerp(s0, td, q[:, None]); hgt = .0008 + (lift - .0008 + B[i, 0]) * smooth(0, .34, q - x0 * .5) * (1 - .45 * smooth(.75, 1, q)); P.append(np.array([sk.at(e[None], v)[0] for e, v in zip(d, hgt)]))
        P = np.stack(P); H.sheet(P, wide(n, turns, seed), on_head(P.shape[0] * P.shape[1]), np.broadcast_to(sk.C, P.shape), v1=.86)
    # the tail: sheets round one middle line, waves in step, thinner to the end
    prof = PchipInterpolator([0, .07, .25, .55, .85, 1], [.016, .021, .039, .043, .029, .010]); x = np.linspace(0, 1, 35); X = np.array([1.0, 0, 0])
    for ring, n, turns, most in ((.30, 16, 1.5, 1.0), (.66, 36, 3, 1.0), (1.0, 62, 5, .97)):
        B = bundles(n, 7, .0042 * ring, .004); P = []; C = []
        for i in range(n):
            q = x * B[i, 3] * most; ph = -np.pi / 2 + 2 * np.pi * i / (n - 1); c = core(q); tg = core(q, 1); tg /= np.linalg.norm(tg, axis=1, keepdims=True); up = np.cross(tg, X); a = ph + .45 * q; g = smooth(.10, .5, q)[:, None]
            o = X * np.cos(a)[:, None] + up * np.sin(a)[:, None]; side = up * np.cos(a)[:, None] - X * np.sin(a)[:, None]; flat = X * np.cos(a)[:, None] + .80 * up * np.sin(a)[:, None]; z = (q * 13 + B[i, 2] + .5 * np.sin(ph))[:, None]
            P.append(c + flat * (prof(q) * ring)[:, None] + smooth(.05, .25, q)[:, None] * (o * B[i, 0] + side * B[i, 1]) + g * (X * .011 * np.sin(z) + o * .005 * (1 + np.cos(z)))); C.append(c)
        P, C = np.stack(P), np.stack(C); H.sheet(P, wide(n, turns, .3), full(h, wt(np.tile(x, n))), C)
    a = np.linspace(0, 2 * np.pi, 15)[:-1]; b = np.linspace(0, 2 * np.pi, 9)[:-1]; ax = core(.03, 1); ax /= np.linalg.norm(ax); s2 = np.cross(ax, X); c0 = core(.035)
    H.band = (np.array([c0 + (X * np.cos(p) + s2 * np.sin(p)) * (.0205 + .0065 * np.cos(q)) + ax * .010 * np.sin(q) for p in a for q in b]), geo.grid(14, 8, True) + [[13 * 8 + j, 13 * 8 + (j + 1) % 8, (j + 1) % 8, j] for j in range(8)])
    # fine locks at the temples, in front of the ears
    cw = (1 - SHEET) / 4
    for side in (1, -1):
        for az, el, L, w, z0 in ((54, 20, .125, .0052, 0), (58, 14, .150, .0060, .5), (61, 9, .095, .0045, 1.0), (57, 17, .075, .0034, 1.6)):
            L *= r.uniform(.9, 1.1); q = np.linspace(0, 1, 30); s0 = sk.at(direction(np.float64(side * az), np.float64(el))[None], .002)[0]; e1 = sk.at(direction(np.float64(side * (76 - 3 * z0)), np.float64(-6))[None], .008)[0]; e2 = e1 + np.array([-side * .002, -L * .5, .004]); e3 = e1 + np.array([-side * .010, -L, .012])
            P = CubicSpline([0, .38, .72, 1], np.array([s0, e1, e2, e3]))(q); N = P - sk.C; N[:, 1] *= .2; N /= np.linalg.norm(N, axis=1, keepdims=True); S = np.cross(np.gradient(P, axis=0), N); S /= np.linalg.norm(S, axis=1, keepdims=True); g = smooth(.25, .6, q)[:, None]; z = (q * 7.5 + z0)[:, None]
            P = P + g * (S * .005 * np.sin(z) * side + N * .003 * (1 + np.cos(z))); wd = w * (1 - .7 * q[:, None] ** 2); Q = np.stack([P - S * wd, P + S * wd]); H.sheet(Q, SHEET + cw * (int(r.integers(4)) + np.array([.04, .96])), on_head(60), np.broadcast_to(sk.C, Q.shape))
    return H
