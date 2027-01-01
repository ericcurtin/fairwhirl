# SPDX-License-Identifier: Apache-2.0
"""Four more golfers: the tea grower, the sheep shearer, the bridge engineer and the ice fisher."""
from cast import *
from hair import Hair, angles, chain, direction, line, slerp, HAIRLINE_F, HAIRLINE_M



class Garment(Garment):
    """Half as many pixels for the relief as for the colour: every golfer has to be downloaded."""
    def finish(s, *a, **k):
        p = super().finish(*a, **k); n = p.mat.get("normal")
        if n is not None and len(n) > 1000: p.mat["normal"] = n.reshape(len(n) // 2, 2, len(n) // 2, 2, 3).mean((1, 3))
        if p.name == "hat": p.mat["double"] = True  # it comes off
        return p


def soften(F, W, n=24):
    """Evens the weights of loose cloth over its neighbours, so that a wide sleeve does not tear at the armpit."""
    import scipy.sparse as sp
    e = np.array([(q[i], q[i - 1]) for q in F for i in range(len(q))]); m = W.shape[0]; e = np.concatenate([e, e[:, ::-1]])
    A = sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (m, m)).tocsr(); A.data[:] = 1; A = sp.diags(1 / np.maximum(np.asarray(A.sum(1)).ravel(), 1)) @ A
    W = np.asarray(W.todense() if sp.issparse(W) else W)
    for _ in range(n): W = .5 * W + .5 * (A @ W)
    return W


XIULAN = dict(
    macro=dict(gender=0, age=.84, muscle=.42, weight=.40, height=.60, proportions=.45, cup=.3, firm=.35, race={"asian": 1.0}),
    detail={"head-round": .25, "head-diamond": .35, "head-scale-vert-decr": .15, "head-age-incr": .30, "eye-scale-incr": .8, "eye-height2-incr": .2, "eye-corner2-up": .25, "eye-bag-incr": .15, "eye-eyefold-down": .3,
            "nose-scale-vert-decr": .25, "nose-width2-incr": .25, "nose-volume-incr": .25, "nose-point-up": .25, "mouth-angles-up": .55, "mouth-scale-horiz-incr": .15, "mouth-laugh-lines-in": .25, "mouth-lowerlip-volume-incr": .2,
            "cheek-bones-incr": 1.0, "cheek-volume-incr": .5, "chin-width-decr": .35, "chin-prominent-incr": .25, "chin-height-decr": .2, "ear-lobe-incr": .8, "ear-scale-incr": .3, "neck-scale-vert-decr": .1},
    style=dict(head=1.24, eye=1.30, hand=1.12, foot=1.06, eye_open=-.04),
    mood={"mouthSmileLeft": .52, "mouthSmileRight": .52, "cheekSquintLeft": .28, "cheekSquintRight": .28, "eyeSquintLeft": .28, "eyeSquintRight": .28, "browOuterUpLeft": .30, "browOuterUpRight": .22, "browInnerUp": .12},
    seed=31,
    look=dict(tone="e3b68f", light="f1cba9", warm="bf835b", blush="d57d62", blush_k=.45, nose_k=.15, lip="bf7168", lip_k=.6, liner_k=.55, liner=.0016, shadow="b07d57", shadow_k=.28,
              src="old_asian_female/old_lightskinned_female_diffuse2.png", detail=.5, iris=.66, pupil=.42, eye=("1a0e08", "56321c", "8c6038"), scalp="c9bfb2", scalp_k=.55,
              brow=dict(pts=[(.18, .27, .034), (.42, .36, .040), (.66, .35, .032), (.88, .22, .010)], col="b9b3aa", n=420, hair=6, lift=.002),
              lash=.6, lash_spikes=(8, 0), lash_base=.5, lash_col="3a2c24"),
    hair=dict(col=("9f9b95", "dad6cf", "fbf9f5"), root=.10, tip=.10, sheen=.30, rough=.55, seed=41, contrast=1.1),
)

BAZ = dict(
    macro=dict(gender=1, age=.575, muscle=.97, weight=.54, height=.66, proportions=.66, race={"caucasian": 1.0}),
    detail={"head-invertedtriangular": .35, "head-scale-vert-incr": .35, "head-fat-decr": .12, "eye-scale-incr": .8, "eye-height2-incr": .25, "eye-corner2-up": .2, "eye-bag-incr": .08, "eye-trans-in": .15,
            "nose-scale-vert-incr": .35, "nose-curve-concave": .45, "nose-point-up": .45, "nose-scale-depth-incr": .45, "nose-scale-horiz-decr": .1, "nose-volume-incr": .25,
            "mouth-scale-horiz-incr": .6, "mouth-angles-up": .5, "mouth-laugh-lines-in": .1, "chin-width-decr": .25, "chin-height-incr": .45, "chin-prominent-incr": .4, "chin-bones-incr": .3,
            "cheek-bones-incr": .9, "cheek-volume-decr": .25, "ear-scale-incr": .55, "ear-wing-incr": .7, "eyebrows-trans-down": .2, "neck-scale-vert-incr": .3, "stomach-tone-incr": .5,
            "torso-vshape-incr": .6, "upperarm-shoulder-muscle-incr": .8, "upperleg-muscle-incr": .5, "lowerleg-muscle-incr": .5},
    style=dict(head=1.20, eye=1.28, hand=1.04, foot=1.1, eye_open=-.06),
    mood={"mouthSmileLeft": .70, "mouthSmileRight": .70, "cheekSquintLeft": .3, "cheekSquintRight": .3, "eyeSquintLeft": .28, "eyeSquintRight": .28, "browInnerUp": .02, "browOuterUpLeft": .25, "browOuterUpRight": .32},
    morphs={"smile": {"browInnerUp": 0, "browOuterUpLeft": .40, "browOuterUpRight": .40, "eyeSquintLeft": .35, "eyeSquintRight": .35},
            "laugh": {"browInnerUp": 0, "browOuterUpLeft": .55, "browOuterUpRight": .55}},
    seed=33,
    look=dict(tone="dc9a6c", light="ecb287", warm="b86844", blush="cf6444", blush_k=.32, nose_k=.28, lip="a9604f", lip_k=.45, liner_k=.35, liner=.0013, shadow="a46a4a", shadow_k=.28,
              src="middleage_caucasian_male/middleage_lightskinned_male_diffuse.png", detail=.4, freckles=.35, iris=.64, pupil=.42, eye=("1d3528", "4c7a58", "93b57c"),
              brow=dict(pts=[(.17, .24, .055), (.42, .32, .064), (.68, .30, .054), (.94, .15, .018)], col="8f5a2c", n=560, hair=8, lift=.004),
              lash=.35, lash_spikes=(6, 0), lash_base=.5, lash_col="5a3820", stubble=.2, stubble_col="8a5630", scalp="b87a48", scalp_k=.6),
    hair=dict(col=("7d4722", "c07f40", "f0c27c"), root=.18, tip=.40, sheen=.22, rough=.8, seed=19),
)


def low_bun(h, look):
    """Combed flat to a coil at the nape, with a wooden pin through it."""
    H = Hair(h); sk = H.sk; r = H.rng; tie = (180, -19)
    H.cap(line(HAIRLINE_F), tie, cols=96, rows=14, lift=.007, ridge=.0026, k=33, stop=.96)
    ax = np.array([0, -.10, -1.0]); ax /= np.linalg.norm(ax); R = .046; c = sk.at(direction(*map(np.float64, tie))[None], .012)[0]
    S1 = np.array([1.0, 0, 0]); S2 = np.cross(ax, S1); m = 26
    for k in range(4):  # strands wound round and in, each lying on the one before
        t = np.linspace(0, 1, m); a = 2 * np.pi * (1.35 * t + k / 4); q = R * (1.0 - .78 * t); up = .008 + .034 * np.sin(np.pi / 2 * t) ** 1.2
        o = np.cos(a)[:, None] * S1 + np.sin(a)[:, None] * S2; N = o * (1.05 - t)[:, None] + ax * (.35 + .9 * t)[:, None]; N /= np.linalg.norm(N, axis=1, keepdims=True)
        H.lock(c + o * q[:, None] + ax * up[:, None], N, .034 * r.uniform(.92, 1.08), .34, k, seg=4, C=c, prof=lambda t: smooth(-.2, .12, t) * (1 - .55 * smooth(.6, 1.03, t)))
    n = 10; e = np.radians(np.linspace(-20, 85, 6)); a = np.arange(n) * 2 * np.pi / n
    V = np.array([c + ax * .004 + R * .92 * np.cos(x) * (np.cos(b) * S1 + np.sin(b) * S2) + ax * .036 * np.sin(x) for x in e for b in a]); F = geo.grid(6, n, True); f = F[2 * n]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - c) < 0: F = [q[::-1] for q in F]
    uv = np.array([(H.CAP * (.1 + .7 * j / n), .3 + .1 * i) for i in range(6) for j in range(n)]); H._add(V, F, [uv[f] for f in F], H.head(len(V)), c)
    # a few that got away
    for g, az, el, L in ((1, 68, 8, .055), (-1, 66, 9, .065), (1, 79, -5, .04), (-1, 80, -5, .035)):
        H.scalp_lock(g * az, el, L, .013, lambda d, t, g=g: np.array([g * (.10 - .5 * t), -1, .05 - .4 * t]), n=8, lift=(.001, .003, .003, .003), thick=.2, prof=lambda t: smooth(-.4, .25, t) * (1 - .95 * smooth(.3, 1.0, t)))
    H.pin = (c + ax * .026, S1 * .8 + S2 * .55)
    return H


def mullet(h, look):
    """Short in front and round the ears, down to the shoulders behind."""
    H = Hair(h); sk = H.sk; r = H.rng; ln = line([(0, 44), (18, 46), (36, 44), (50, 31), (62, 20), (74, 2), (82, -6), (90, 2), (98, 10), (108, 4), (118, -12), (135, -32), (180, -42)])
    crown = (165, 62); H.cap(ln, crown, cols=72, rows=9, lift=.006, ridge=.002, k=19, wave=.3); C = direction(*map(np.float64, crown)); b = h.bvh()
    away = lambda d: (lambda f: f / max(np.linalg.norm(f), 1e-6))(d * (C @ d) - C)
    for x, cnt, L, w, v in ((.97, 26, .085, .032, .010), (.74, 30, .095, .036, .013), (.50, 24, .10, .040, .016), (.26, 15, .11, .044, .018)):
        for i in range(cnt):
            az = (i + r.uniform(-.25, .25) + .5 * (x < .8)) / cnt * 256 - 128 if x > .6 else (i + r.uniform(-.25, .25)) / cnt * 360 - 180
            R = direction(np.float64(az), np.float64(ln(az)) + 3); d = slerp(C, R, x); a2, e2 = angles(d); side = smooth(42, 78, abs(az)); tw = r.uniform(-.16, .16); behind = abs(az) > 128
            def flow(d, t): return away(d) * np.array([1, 1, .6]) if behind else np.array([.18 * (1 - side) + tw, .30 * (1 - side) - .62 * side - .4 * t, -1.0])
            H.scalp_lock(float(a2), float(e2), L * (1 - .45 * side * (x > .6)) * r.uniform(.85, 1.15), w * r.uniform(.85, 1.15), flow, n=6, seg=2 if x > .3 else 3, lift=(v * .35, v * (1 - .3 * side), v * (1 - .3 * side), v * (.6 - .2 * side) + r.uniform(0, .003)), thick=.13 - .04 * side, roll=r.uniform(-.1, .1), prof=lambda t: smooth(-.5, .2, t) * (1 - .9 * smooth(.5, 1.03, t)))
    # the long part: over the back of the head, then down the neck
    neck = h.J["neck"]; zc = .5 * (neck[2] + h.J["spine-3"][2]); low = neck[1] - look.get("long", .085)
    def back(az, y):
        d = np.array([np.sin(np.radians(az)), 0, np.cos(np.radians(az))]); c = np.array([0, y, zc]); q = b.ray_cast((c + d * .4).tolist(), (-d).tolist(), .4)[0]
        return .07 if q is None else min(float(np.linalg.norm(np.array(q) - c)), .16)
    runs = []
    for lift, cnt, L, w in ((.004, 11, .0, .046), (.013, 12, .012, .042), (.021, 10, -.012, .038)):
        for i in range(cnt):
            u = (i + .5 + r.uniform(-.3, .3)) / cnt * 2 - 1; az = 180 + u * 72; P, N = [], []; e0 = 32 - 14 * abs(u) + r.uniform(-6, 6)
            for e in np.linspace(e0, -24, 7): d = direction(np.float64(az), np.float64(e)); P.append(sk.at(d[None], .003 + lift * smooth(e0, -18, e))[0]); N.append(d)
            p = P[-1]; rh = np.hypot(p[0], p[2] - zc); ah = np.degrees(np.arctan2(p[0], p[2] - zc)) % 360; a1 = 180 + u * 58; ye = low - L + .035 * abs(u) + r.uniform(-.012, .012)
            for f in np.linspace(0, 1, 10)[1:]:
                y = p[1] + (ye - p[1]) * f; a = ah + (a1 - ah) * f; g = smooth(0, .75, f); q = max(rh * (1 - g) + (back(a, y) + lift + .006) * g, back(a, y) + lift * .8 + .004) + .016 * max(f - .75, 0) * 4 * (.6 + .4 * np.sin(i * 2.1))
                d = np.array([np.sin(np.radians(a)), 0, np.cos(np.radians(a))]); P.append(np.array([0, y, zc]) + d * q); N.append(d + [0, .15, 0])
            P, N = np.array(P), np.array(N); P[1:] = nd.gaussian_filter1d(P, 1.2, axis=0, mode="nearest")[1:]; N = nd.gaussian_filter1d(N, 1.5, axis=0, mode="nearest"); N /= np.linalg.norm(N, axis=1, keepdims=True)
            S = np.cross(np.gradient(P, axis=0), N); S /= np.linalg.norm(S, axis=1, keepdims=True); t = np.linspace(0, 1, len(P))
            P = P + S * (.007 * np.sin(t * 11 + i * .9) * smooth(.3, .7, t))[:, None] + N * (.004 * np.sin(t * 13 + i * .9) * smooth(.4, .8, t))[:, None]; runs.append((P, N, w * r.uniform(.85, 1.15)))
    top = sk.C[1] - .045; f = chain(h, np.stack([0 * np.linspace(0, 1, 9), np.linspace(top, low - .02, 9), np.interp(np.linspace(0, 1, 9), [0, .4, 1], [sk.C[2] - .10, neck[2] - .075, neck[2] - .10])], 1), 3)
    H.W = [np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) for w in H.W]
    for P, N, w in runs: H.lock(P, N, w, .24, None, f(np.clip((top - P[:, 1]) / (top - low + .02), 0, 1)), seg=2, C=np.repeat(np.stack([0 * P[:, 0], P[:, 1], np.full(len(P), neck[2])], 1), 3, 0), flat=.2, prof=lambda t: smooth(-.12, .18, t) * (1 - .85 * smooth(.6, 1.03, t)))
    return H


def horseshoe(h, look, name="moustache"):
    """A moustache that goes on down both sides of the mouth."""
    from skin import follow, onto_face
    H = Hair(h); r = H.rng; m = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]
    yy = np.linspace(m[1] - .2 * s, m[1] - 1.5 * s, 240); z = onto_face(h, 0 * yy, yy)[:, 2]; b = int(np.argmax(z[:130])) + 6
    while z[b + 1] <= z[b]: b += 1
    c = b + 6 + int(np.argmax(z[b + 6:b + 50]))
    while z[c + 1] <= z[c]: c += 1
    y0, y1 = yy[b], yy[c]; dy = y0 - y1; zl = z[b:c].max(); mid = np.array([m[0], y1, zl - .05])

    def put(x, y, w, off, g, thick=.30):
        P = onto_face(h, m[0] + g * x, y); k = np.gradient(P[:, 2]); P[:, 2] = nd.gaussian_filter1d(P[:, 2], 1.2, mode="nearest") + 0 * k; n = len(x)
        N = np.stack([g * 6 * x, .15 * np.ones(n), np.ones(n)], 1); N /= np.linalg.norm(N, axis=1, keepdims=True); t = np.linspace(0, 1, n)
        H.lock(P + N * (off * (.45 + .75 * np.sin(np.pi * np.clip(t * .85 + .08, 0, 1))))[:, None], N, w * r.uniform(.88, 1.12), thick, None, seg=2, C=mid, prof=lambda t: smooth(-.45, .15, t) * (1 - .8 * smooth(.6, 1.03, t)))
    for row, (cnt, w, off) in enumerate(((8, .021, .005), (7, .020, .008))):
        for g in (1, -1):
            for i in range(cnt):
                u = (i + .5) / cnt; t = np.linspace(0, 1, 8)
                put((.012 + .24 * u + (.10 + .20 * u) * t) * s, y0 - dy * (.10 + .10 * u) - dy * (.70 + .50 * u) * t ** 1.3, w, off, g)
    for row, (cnt, off) in enumerate(((6, .0045), (5, .0075))):  # down to the chin
        for g in (1, -1):
            for i in range(cnt):
                u = (i + .5) / cnt; t = np.linspace(0, 1, 8); x0 = .36 + .13 * u
                put((x0 + .07 * np.sin(np.pi * np.clip(t * 1.1, 0, 1)) - .05 * t) * s, y0 - dy * (.55 + .5 * u) - (.60 + .10 * np.sin(i * 2.3) - .10 * u) * s * t, .021, off * .8, g, .20)
    hair.pad_weights(H); p = H.part(dict(look, root=.1), name, 512)
    # it makes room for a smile
    q = np.abs(p.v[:, 0] - m[0]) / s; up = smooth(.42, .10, q) * smooth(y1 - .35 * s, y1, p.v[:, 1]); out = np.sign(p.v[:, 0] - m[0]) * smooth(.15, .38, q)
    lift = lambda y, x: np.stack([x * out, y * up, 0 * up], 1)
    i, w = h.bind(p.v, 6); p.morphs = follow(h, i, w, dict(smile=lift(.0035, .003), laugh=lift(.0045, .004), jaw_open=lift(.0015, 0)))
    return p


def hat_bone(h):
    """The hat has a bone of its own, so it can come off."""
    p = np.array([0, h.skull.top - .045, h.skull.C[2]])
    h.bones["hat"] = dict(head=p, tail=p + [0, .08, 0], parent="head"); h.names.append("hat"); h.W = np.concatenate([h.W, np.zeros((len(h.W), 1))], 1)


def brim_hat(h, crown, brim, drop, y_front, y_back, clear=.014, high=.035, thick=.0035, n=60, name="hat"):
    """A crown and a wide brim in one piece, unrolled as two round sheets. Paint space: x and z are the way out from the middle, in metres along the surface.
    crown: (share of the ring, share of the height) from the middle out. brim(a): width. drop(a, t): height along the brim."""
    sk = h.skull; a = np.arange(n) * 360 / n - 180; co = np.cos(np.radians(a)); d = np.stack([np.sin(np.radians(a)), 0 * a, co], 1); base = y_back + (y_front - y_back) * (.5 + .5 * co)
    R = head_ring(sk, a, base, clear); ctr = np.array([0, 0, sk.C[2]]); r0 = np.linalg.norm((R - ctr) * [1, 0, 1], axis=1); r0 = nd.gaussian_filter1d(r0, 2, mode="wrap"); top = sk.top + high
    rows = [ctr + d * (r0 * k)[:, None] + np.stack([0 * a, base + (top - base) * q + (top - base.mean()) * 0, 0 * a], 1) for k, q in crown]
    w = brim(a); out = [ctr + d * (r0 + w * t)[:, None] + np.stack([0 * a, base + drop(a, t), 0 * a], 1) for t in np.linspace(0, 1, 7)[1:]]
    top_ = rows + out; under = [q - [0, thick, 0] for q in out[::-1]] + [rows[-1] - [0, thick, 0] - d * .002, rows[-1] + [0, .010, 0] - d * .012]
    g = Garment(h, name); W = rigid(h, n, "hat")

    def sheet(L, id, up):
        s = np.r_[0, np.cumsum([np.linalg.norm(L[i + 1] - L[i], axis=1).mean() for i in range(len(L) - 1)])]
        if up: s = s + np.linalg.norm((L[0] - ctr) * [1, 0, 1], axis=1).mean()
        else: s = s[-1] - s + .05
        V = np.concatenate(L); P = np.concatenate([d * q for q in s]); F = geo.grid(len(L), n, True); f = F[(len(L) - 3) * n if up else n]
        if up:  # close the top
            V = np.concatenate([V, [L[0].mean(0)]]); P = np.concatenate([P, [[0, 0, 0]]]); F = [[(j + 1) % n, j, len(V) - 1] for j in range(n)] + F
        q = [x if (np.cross(V[x[1]] - V[x[0]], V[x[2]] - V[x[0]]) @ [0, 1, 0] > 0) == up else x[::-1] for x in F[:n]] if up else []
        flip = (np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]])[1] > 0) != up; q += [x[::-1] if flip else x for x in (F[n:] if up else F)]
        g.add(V, q, np.repeat(W[:1], len(V), 0), P, uv=[P[x][:, [0, 2]] for x in q], ft=q, id=id, boost=1 if up else .75)
        return s
    s = sheet(top_, 0, True); sheet(under, 1, False)
    return g, dict(band=s[len(rows) - 1], edge=s[-1], ring=r0.mean())


def straw(P, c0, c1, c2):
    """Plaited strips, over and under, round a middle."""
    a = np.arctan2(P[..., 0], P[..., 2]); s = np.hypot(P[..., 0], P[..., 2]); row = s / .0075; k = np.floor(row); n = 16 * 2 ** np.clip(np.ceil(np.log2(np.maximum(s, .004) * 2 * np.pi / .0085 / 16)), 0, 6)
    u = a / (2 * np.pi) * n; j = np.floor(u); over = (k + j) % 2 > .5; fu, fr = u - j, row - k
    x = np.where(over, fu, fr); y = np.where(over, fr, fu); hgt = np.sin(np.pi * x) * (.55 + .45 * np.sin(np.pi * y)) ; tone = noise(np.stack([np.where(over, k, j * 3.7), np.where(over, 9.0, 40 + k // 40), 0 * k], -1) * 1.7 + .3, 5)
    c = mix(np.broadcast_to(c0, P.shape), c1, .5 + .5 * tone); c = mix(c, c2, .75 * smooth(.45, .0, hgt)); c = c * (1 + .10 * noise(np.stack([x * 1.5, y * 9, k + j], -1), 4))[..., None]
    return c, .0011 * hgt


def linen(P, N, k=1.0, seed=4):
    """Uneven threads both ways."""
    t = lambda a, b: noise(np.stack([a * 1300, b * 60, 0 * a], -1), seed) * .6 + noise(np.stack([a * 420, b * 22, 0 * a], -1), seed + 1) * .5
    q = np.where(np.abs(N[..., 0]) > .7, P[..., 2], P[..., 0]); f = t(q, P[..., 1]) + t(P[..., 1], q)
    return .00016 * k * f, 1 + .055 * k * f


def sprig(u, v, r):
    """Two leaves and a bud."""
    q = 0
    for t, l in ((.85, 1.0), (-.85, 1.0), (0, .62)):
        x, y = u * np.cos(t) - v * np.sin(t), u * np.sin(t) + v * np.cos(t); y = y / (r * l); q = np.maximum(q, smooth(.05, -.05, np.abs(x) / (r * l) - .30 * np.sin(np.pi * np.clip(y, 0, 1)) ** .8) * (y > 0) * (y < 1))
    return np.maximum(q, smooth(.0014, .0007, np.abs(u)) * (v < .1 * r) * (v > -.55 * r))


def stand_collar(g, loop, body, h, high=.026, n=64):
    p = resample(loop, n); p = geo.relax_loop(p, 4); c = p.mean(0); o = (p - c) * [1, 0, 1]; o /= np.linalg.norm(o, axis=1, keepdims=True); up = np.array([0, 1.0, 0]) - o * .30; up /= np.linalg.norm(up, axis=1, keepdims=True)
    q = p + up * high * .40; b = band(h, q, nearest_w(q, *body), up, high, .0032)
    g.add(b[0], b[1], b[2], np.c_[b[0][:, 0], np.repeat([-.5, -.5, -.3, .3, .5, .5], n), b[0][:, 2]], uv=b[3], ft=b[4], id=2)


def tilt(g, h, deg):
    """Pushes a hat back, so that the sun reaches the eyes."""
    c = np.array([0, h.J["l-eye"][1] + .09, h.skull.C[2]]); a = np.radians(deg); M = np.array([[1, 0, 0], [0, np.cos(a), np.sin(a)], [0, -np.sin(a), np.cos(a)]])
    for p in g.p: p["v"] = (p["v"] - c) @ M.T + c


def tuck(H, g, n=60):
    """Lays hair that would come through the brim under it."""
    u = g.p[1]["v"]; u = u.reshape(-1, n, 3)[:7][::-1]; c = np.array([0, 0, H.sk.C[2]]); az = np.arctan2(u[1, :, 0], u[1, :, 2] - c[2]); rad = np.hypot(u[..., 0], u[..., 2] - c[2])
    crown = g.p[0]["v"]; crown = crown[(crown[:, 1] > crown[:, 1].max() - .035) & (np.hypot(crown[:, 0], crown[:, 2] - c[2]) < .085)]; top = crown[:, 1]
    for V in H.V:
        a = np.arctan2(V[:, 0], V[:, 2] - c[2]); r = np.hypot(V[:, 0], V[:, 2] - c[2]); j = np.abs((a[:, None] - az + np.pi) % (2 * np.pi) - np.pi).argmin(1)
        y = np.array([np.interp(q, rad[:, k], u[:, k, 1]) for q, k in zip(r, j)]); m = (r > rad[0, j] - .006) & (r < rad[-1, j]); V[m, 1] = np.minimum(V[m, 1], y[m] - .005)
        # and under the crown
        m = np.where((r < .075) & (V[:, 1] > top.max() - .09))[0]
        if len(m): q = np.argsort(np.hypot(V[m, None, 0] - crown[:, 0], V[m, None, 2] - crown[:, 2]), 1)[:, :4]; V[m, 1] = np.minimum(V[m, 1], top[q].min(1) - .005)


def sun_hat(h, o):
    J = h.J; sk = h.skull; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}
    # the hat: a low dome, a brim that dips behind and lifts a little in front
    cn = lambda a: np.cos(np.radians(a)); g4, H_ = brim_hat(h, [(.10, 1.0), (.34, .97), (.58, .87), (.78, .68), (.92, .42), (1.0, .14), (1.02, 0)], lambda a: .134 - .034 * np.maximum(cn(a), 0) ** 2 + .007 * np.sin(np.radians(a * 2 + 40)) + .004 * np.sin(np.radians(a * 5)),
                              lambda a, t: -.030 * t - .022 * t * t + .034 * t * t * np.maximum(cn(a), 0) ** 2 - .016 * t * np.maximum(-cn(a), 0) + .006 * t * np.sin(np.radians(a * 3 + 50)), J["l-eye"][1] + .082, sk.C[1] + .045, clear=.013, high=.030)

    def paint_hat(P, N, i, A):
        c0, c1, c2 = (rgb(q) for q in o["straw"]); c, h1 = straw(P, c0, c1, c2); s = np.hypot(P[..., 0], P[..., 2]); a = np.degrees(np.arctan2(P[..., 0], P[..., 2])); top_ = i == 0
        k = smooth(H_["band"] - .036, H_["band"] - .035, s) * smooth(H_["band"] + .001, H_["band"], s) * top_; lk, tone = linen(np.stack([a * .0018, s, 0 * s], -1), 0 * P, 1.0); c = mix(c, col["ribbon"] * tone[..., None], k); h1 = h1 * (1 - k) + k * (.0012 + lk + .0005 * np.sin(s * 900))
        e = smooth(H_["edge"] - .008, H_["edge"] - .007, s); c = mix(c, col["ribbon"], e * (.0 + 1.0 * top_)); c = np.where(top_[..., None], c, c * .86)
        return c * (1 + .10 * fbm(P * 26, 3, 7))[..., None], h1
    tilt(g4, h, 8); return g4, paint_hat


XIULAN_LOOKS = {
    "garden": dict(top="e9dfc6", trim="2f4680", sprig="f1ead6", legs="33487f", shoe=("3a4f86", "2f4680", "e8dcc0"), ribbon="2f4680", straw=("dcb873", "c79a52", "8a6231"), knot="2f4680"),
    "autumn": dict(top="c4613a", trim="5a2a35", sprig="f2c987", legs="efe5cf", shoe=("5a2a35", "3f1d26", "c4613a"), ribbon="5a2a35", straw=("c9a878", "a98452", "6e5130"), knot="f2c987"),
}


def slim(h, v, ref, y_hem, by=.026):
    """Trousers a little narrower where a tunic hangs over them, so that a bent leg stays inside."""
    k = by * smooth(y_hem + .004, y_hem + .06, ref[:, 1]) * smooth(.015, .06, np.abs(ref[:, 0])); a, b = h.J["l-upper-leg"], h.J["l-knee"]; t = (ref[:, 1] - a[1]) / (b[1] - a[1]); c = a + t[:, None] * (b - a); c[:, 0] *= np.sign(ref[:, 0])
    r = ref - c; r[:, 1] = 0; return v - r / np.maximum(np.linalg.norm(r, axis=1), 1e-6)[:, None] * k[:, None]


def xiulan_v2(kind="garden"):
    sp = XIULAN; o = XIULAN_LOOKS[kind]; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}; h = body.Human(sp); h.bvh(); sk = h.skull = hair.Skull(h); J = h.J
    H = low_bun(h, sp["hair"]); hat_bone(h); hip0 = J["l-upper-leg"][1]; y_hem = hip0 - .19; hem_bones(h, y_hem, .20); D = Dress(h); hip = D.hip; sh = J["l-shoulder"][1]
    # wide trousers that end above the ankle
    yt = J["spine-4"][1] + .02; hem = J["l-ankle"][1] + .055
    s, d = trousers(D, yt, hem, .012, .084, .094, slack=-.04); W = s.M @ h.W; worn, wornW = (d, s.F), W; g = Garment(h, "bottom"); s.v, d = [slim(h, q, d, y_hem) for q in (s.v, d)]; keep = [min(s.v[q][:, 1]) < hip + .04 for q in s.F]
    r, rest = seal(Sheet(s.F, s.M, s.v).keep(keep), Sheet(s.F, s.M, s.v).keep(keep).v, Sheet(s.F, s.M, d).keep(keep).v, .014, .004); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0)
    # the tunic, open at the sides below the hip
    La = h.arm(J["l-hand"][None])[0][0]; Ls = La * .72
    s, rest, d, f = shirt(D, (.070, .068), .012, .020, Ls, hip + .005, .012, .062, .074, waist=.030, slack=-.03, extend=.195, over=worn, frames=36, pins=(.012, .07))
    zc = J["l-shoulder"][2] - .005; hy = rest[:, 1].min(); aw = parts_of(h, s)[0]
    slit = np.where((rest[:, 1] < hip + .03) & (aw < .3), np.maximum(np.abs(rest[:, 2] - zc - .004) - .020 * smooth(hip - .01, hy, rest[:, 1]) - .001, rest[:, 1] - hip + .03), .05)
    a, b = Sheet(s.F, s.M, rest).cut(slit).main(), Sheet(s.F, s.M, d).cut(slit).main()
    r, rr = seal(a, a.v, b.v, .012, .0035); W2 = hem_weights(r.v, r.M @ h.W, *worn, wornW, hip + .15, hip + .02, parts_of(h, r)[0]); W2 = hang(h, r.v, soften(r.F, W2), y_hem, smooth(.25, .05, parts_of(h, r)[0]))
    g2 = Garment(h, "top"); g2.add(r.v, r.F, W2, rr, panel=top_panels(h, r, rr), id=0)
    lo = neck_loop(b.v, b.F, h); body_ = (b.v, b.M @ h.W); stand_collar(g2, b.v[lo], body_, h); yb = b.v[lo][:, 1].min(); add_buttons(g2, b.v, b.F, b.M @ h.W, yb, 4, gap=.036, r=.0068, first=.012)
    L = [a.v[l] for l in geo.boundary(a.F)]; ends = [l for l in L if abs(l[:, 0].mean()) > .15]; low = [l for l in L if abs(l[:, 0].mean()) < .15 and l[:, 1].mean() < sh - .1]; ny = a.v[neck_loop(a.v, a.F, h)][:, 1].min()

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; fr = N[..., 2] > 0; h1, k = linen(P, N, 1.2); c = np.broadcast_to(col["top"], P.shape) * k[..., None]; arm = A["arm"] > Ls - .10
        ec = np.where(arm, edge_dist(P, ends), 1); eh = edge_dist(P, low) if low else np.ones_like(x); h1 = h1 + cloth_folds(P, 1.0, 5)
        c = mix(c, col["trim"] * k[..., None], smooth(.0245, .0238, ec)); h1 = h1 - .0009 * smooth(.0014, .0004, np.abs(ec - .0245))
        # a printed border above the hem
        yy = y - hy; bd = smooth(.0705, .0695, yy); c = mix(c, col["trim"] * k[..., None], bd); u = np.where(np.abs(N[..., 0]) > .8, z, x); q = np.floor(u / .050); up = np.where(q % 2 > .5, 1, -1)
        c = mix(c, col["sprig"], sprig(u - (q + .5) * .050, up * (yy - .034) + .010, .026) * bd); c = mix(c, col["sprig"], (smooth(.0012, .0006, np.abs(yy - .0655)) + smooth(.0012, .0006, np.abs(yy - .008))) * bd)
        c = mix(c, col["trim"], smooth(.0052, .0046, eh) * ~arm)
        # the overlap in front, with a cord edge
        e = np.abs(x - .012); pl = fr * (y > ny - .165); c = mix(c, col["trim"], smooth(.0022, .0014, e) * pl); h1 = h1 + .0009 * smooth(.0024, .0008, e) * pl - .0006 * smooth(.0016, .0005, np.abs(y - ny + .165)) * fr * (np.abs(x) < .012)
        for w in (np.where((np.abs(x) > .1) & (y > sh - .3), np.abs(A["arm"] - .012), 1),): c = c * (1 - .16 * smooth(.0014, .0004, w))[..., None]; h1 = h1 - .0009 * smooth(.0016, .0004, w)
        c = np.where((i == 2)[..., None], col["trim"] * k[..., None], c); c = mix(c, col["sprig"], (i == 2) * smooth(.05, .03, np.abs(P[..., 1] - .32))); c = np.where((i == 3)[..., None], col["knot"], c)
        return c * (1 + .06 * fbm(P * 9, 3, 6))[..., None], np.where(i >= 2, h1 * .3, h1)
    pt = paint_trousers(h, col["legs"], yt, hem, .12, False, cuff=.028)

    def paint_legs(P, N, i, A): c, h1 = pt(P, N, i, A); q, k = linen(P, N, 1.0, 9); return c * k[..., None], h1 * .8 + q
    D.hide(f(h.v, D.base_w(*ARM)), .022, arms=True)
    m, ac, sole = (rgb(q) for q in o["shoe"]); shoes = footwear(D, "low", sock=(-.005, .045), sole=.018, paint=golf_shoe(m, ac, rgb("2a2622"), rgb("f3ecdb"), sole=sole, saddle=False), laces=4, size=512)
    g4, paint_hat = sun_hat(h, o); tuck(H, g4)
    # pin and bangle
    pc, pd = H.pin; pd = pd / np.linalg.norm(pd); V1, F1 = rod(pc + pd * np.linspace(-.075, .070, 6)[:, None], .0032, False, 6); o1, el = J["r-hand"], J["r-elbow"]; u = (o1 - el) / np.linalg.norm(o1 - el); c1 = o1 - u * .030; s1 = np.cross(u, [0, 0, 1.0]); s1 /= np.linalg.norm(s1); s2 = np.cross(u, s1); t = np.arange(20) * 2 * np.pi / 20
    V2, F2 = rod(c1 + (np.cos(t)[:, None] * s1 + np.sin(t)[:, None] * s2) * .036, .0046, True, 6); uv = lambda F, x: [np.tile([[x, .5]], (len(q), 1)) for q in F]
    D.parts.append(Part("trinkets", np.concatenate([V1, V2]), F1 + [[k + len(V1) for k in q] for q in F2], uv(F1, .25) + uv(F2, .75), np.concatenate([rigid(h, len(V1)), rigid(h, len(V2), "lowerarm_twist_r")]), {}, dict(color=np.concatenate([np.ones((8, 4, 3)) * rgb("7a4526"), np.ones((8, 4, 3)) * rgb("5fae86")], 1), rough=.25)))
    D.thin = dict(shoes=.6, top=.60, bottom=.6); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_top, 2048), bottom=(g, paint_legs, 1024), hat=(g4, paint_hat, 1024), shoes=shoes)


def xiulan_v2_b(): return xiulan_v2("autumn")


def tan_lines(h, D, col, P, N, q):
    """Brown where the sun gets in, paler where a sleeve used to be."""
    ta, far = h.arm(P.reshape(-1, 3)); ta, far = ta.reshape(P.shape[:2]), far.reshape(P.shape[:2]); y = P[..., 1]; arm = (far < .11) & (y < h.J['neck'][1]) & (np.abs(P[..., 0]) > .12); pale = col * [1.10, 1.17, 1.22]
    n = .006 * fbm(P * 30, 2, 4); k = np.where(arm, smooth(.180, .150, ta + n), 0); kn = h.J["l-knee"][1]; leg = (y < h.J["l-upper-leg"][1]) & ~arm; k = np.where(leg, smooth(kn + .11, kn + .16, y + n) + smooth(kn - .09, kn - .11, y + n), k)
    col = mix(col, np.clip(pale, 0, 1), np.clip(k, 0, 1) * .8); return mix(col, rgb("b9502f"), .22 * smooth(h.J["neck"][1] + .06, h.J["neck"][1] + .01, y) * smooth(h.J["neck"][1] - .10, h.J["neck"][1] - .02, y) * ~arm)


def long_socks(D, tops, low, paint):
    """Thick wool to below the knee. tops: height of each end, left and right."""
    h = D.h; t = D.t; g = Garment(h, "socks"); v = t.v; top = np.where(v[:, 0] > 0, *tops)
    s = t.cut(soft_min(top - v[:, 1], v[:, 1] - low)); top = np.where(s.v[:, 0] > 0, *tops); y = s.v[:, 1]; dn = top - y; sag = smooth(max(tops) - .02, max(tops) - .05, top)
    k = .0042 + .0042 * smooth(.046, .042, dn) + .0022 * np.sin(dn * 190 + 5 * s.v[:, 2] * 12) * (.35 + 1.3 * sag) * smooth(.05, .09, dn); s.v = s.v + s.normals() * k[:, None]; r = s.rim(.010, .004); P = r.v.copy(); P[:, 1] = np.where(P[:, 0] > 0, *tops) - P[:, 1]
    g.add(r.v, r.F, r.M @ h.W, P, panel=leg_panels(h, r), id=0); D.hide(np.where((np.abs(h.v[:, 1] - low) < 1), np.where(h.v[:, 0] > 0, *tops) - h.v[:, 1], -1) * (h.v[:, 1] > low - .3), .015)
    return g, paint, 512


def sheep(size=512):
    """A woolly head seen from the front, with a look on its face. Colour and cover."""
    from PIL import Image, ImageDraw
    S = 2; im = Image.new("RGBA", (size * S,) * 2, (0, 0, 0, 0)); d = ImageDraw.Draw(im); k = size * S / 100; w, dk, pk = (243, 234, 214, 255), (38, 34, 36, 255), (214, 140, 120, 255)
    e = lambda x, y, a, b, c: d.ellipse([(x - a) * k, (y - b) * k, (x + a) * k, (y + b) * k], fill=c)
    for i in range(13): a = i / 13 * 2 * np.pi; e(50 + 27 * np.sin(a), 42 + 24 * np.cos(a), 13, 13, w)
    e(50, 42, 28, 25, w)
    for g in (1, -1): d.polygon([((50 + g * x) * k, y * k) for x, y in ((20, 44), (42, 38), (46, 47), (36, 55), (20, 54))], fill=dk); d.polygon([((50 + g * x) * k, y * k) for x, y in ((25, 47), (39, 43), (41, 47), (34, 51), (25, 51))], fill=pk)
    d.polygon([(x * k, y * k) for x, y in ((32, 38), (68, 38), (64, 72), (57, 86), (43, 86), (36, 72))], fill=dk); e(50, 38, 18, 9, w); e(43, 34, 8, 7, w); e(57, 34, 8, 7, w)
    for g in (1, -1): e(50 + g * 9, 55, 5, 5.4, w); e(50 + g * 8, 56, 2.2, 2.6, dk); d.line([((50 + g * 16) * k, (46 if g > 0 else 49) * k), ((50 + g * 4) * k, 49 * k)], fill=dk, width=int(3.4 * k)); e(50 + g * 3.5, 77, 1.6, 2.2, pk)
    d.line([(46 * k, 83 * k), (52 * k, 82 * k), (56 * k, 80 * k)], fill=pk, width=int(1.2 * k))
    return np.asarray(im.resize((size, size), Image.LANCZOS), float) / 255


def felt_hat(h, o):
    J = h.J; sk = h.skull; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}
    # a hat with a past: pinched on top, wavy, and a sheep had a piece of it
    cn = lambda a, p=0: np.cos(np.radians(a - p)); bite = lambda a: sum(k * smooth(9, 5, np.abs(a - c)) for c, k in ((-52, .42), (-41, .55), (-63, .34)))
    g4, H_ = brim_hat(h, [(.08, .86), (.30, .88), (.52, .97), (.70, 1.0), (.84, .90), (.94, .60), (1.0, .28), (1.02, 0)], lambda a: (.082 + .010 * cn(a, 180)) * (1 - bite(a)),
                      lambda a, t: -.010 * t + .030 * t * t * np.abs(np.sin(np.radians(a))) ** 3 - .020 * t * t * np.maximum(cn(a), 0) ** 2 + .005 * t * np.sin(np.radians(a * 5 + 30)), J["l-eye"][1] + .078, sk.C[1] + .030, clear=.021, high=.056, thick=.004, n=60)

    def paint_hat(P, N, i, A):
        n = fbm(P * 40, 4, 2); m = fbm(P * 11, 3, 6); s = np.hypot(P[..., 0], P[..., 2]); a = np.arctan2(P[..., 0], P[..., 2]); c = np.broadcast_to(col["felt"], P.shape) * (1 + .10 * n + .16 * m)[..., None]; h1 = .0005 * n + .0014 * m; top_ = i == 0; sb = H_["band"]
        c = mix(c, c * [.62, .55, .46], .75 * smooth(sb - .060, sb - .024, s + .012 * m) * smooth(sb + .012, sb, s) * top_)    # sweat
        k = smooth(sb - .021, sb - .0205, s) * smooth(sb - .003, sb - .0035, s) * top_; w = np.sin(a * 60 + np.where(np.sin((s - sb) * 700) > 0, 1.6, -1.6)); c = mix(c, col["band"] * (1 + .30 * w)[..., None], k); h1 = h1 * (1 - k) + k * (.0016 + .0009 * w)
        e = H_["edge"] - s; c = mix(c, np.clip(c * 1.25, 0, 1), .6 * smooth(.012, .0, e + .006 * n)); h1 = h1 - .0008 * smooth(.0012, .0004, np.abs(e - .010)) + .0004 * smooth(.001, .0004, np.abs(e - .0125)) * (np.sin(a * 330) > 0)
        return np.where(top_[..., None], c, c * .82), h1
    # flatter in the middle than at the sides, where a hand takes hold
    for p in g4.p[:1]: v = p["v"]; q = np.exp(-(v[:, 0] / .030) ** 2) * smooth(sk.top + .012, sk.top + .040, v[:, 1]); v[:, 1] -= .012 * q; q = np.exp(-((v[:, 2] - sk.C[2] - .085) / .035) ** 2) * smooth(sk.top - .03, sk.top + .02, v[:, 1]) * smooth(.012, .04, np.abs(v[:, 0])); v[:, 0] -= np.sign(v[:, 0]) * .016 * q
    tilt(g4, h, 9); return g4, paint_hat


BAZ_LOOKS = {
    "work": dict(shirt=True, top="7ea6c4", line="eadfc6", dark="33527a", rust="b5562f", legs="b98f58", sock="ece2cb", stripes=("d99a2b", "3d5f86"), boot=("5a3a24", "2a2320", "c9a25a"), felt="b79a6c", band="4a3020"),
    "shed": dict(shirt=False, top="3a3b42", line="f3ead6", dark="24252b", legs="a63d2a", sock="8d9096", stripes=("a63d2a", "f3ead6"), boot=("8a5a34", "3a2a20", "a63d2a"), felt="6f6a5e", band="a63d2a"),
}


def baz_v2(kind="work"):
    sp = dict(BAZ, look=dict(BAZ["look"], extra=tan_lines)); o = BAZ_LOOKS[kind]; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str)}; h = body.Human(sp); h.bvh(); sk = h.skull = hair.Skull(h); J = h.J
    H = mullet(h, sp["hair"]); hat_bone(h); D = Dress(h); hip = D.hip; sh = J["l-shoulder"][1]; kn = J["l-knee"][1]; an = J["l-ankle"][1]; zc = J["l-shoulder"][2] - .005
    yt = J["spine-4"][1] + .015; end = hip - .145; s, d = trousers(D, yt, end, .007, .0, .0, thigh_r=.0, slack=-.015, frames=24); worn = (d, s.F)
    s.v = s.v + 0; r, rest = seal(s, s.v, d, .012, .0045); g = Garment(h, "bottom"); g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0)
    if o["shirt"]: s, rest, d, f = shirt(D, (.078, .076), .012, .075, -.006, hip + .075, .009, waist=.012, slack=-.015, extend=.055, over=worn, frames=30, bend=.3, pins=(.012, .08))
    else: s, rest, d, f = shirt(D, (.098, .092), .004, .078, -.030, hip + .075, .005, waist=.004, slack=-.035, extend=.02, over=worn, frames=24)
    r, rr = seal(s, rest, d, .010, .003); g2 = Garment(h, "top"); g2.add(r.v, r.F, r.M @ h.W, rr, panel=top_panels(h, r, rr), id=0); lo = neck_loop(d, s.F, h); yb = d[lo][:, 1].min(); W = s.M @ h.W
    if o["shirt"]: collar(g2, d[lo], (d, s.F), h, stand=.020, fall=.048, point=.026, gap=.050, open_=.9, splay=.9, lift=.005); add_buttons(g2, d, s.F, W, yb, 6, gap=.056, r=.0055, first=.030)
    L = [rest[l] for l in geo.boundary(s.F)]; arms = [l for l in L if abs(l[:, 0].mean()) > .08]; nk = [rest[lo]]; hy = rest[:, 1].min(); mark = sheep(); ry = rest[lo][:, 1].min()

    def paint_shirt(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; fr = N[..., 2] > 0; u = np.where(np.abs(N[..., 0]) > .8, z, x); n = fbm(P * 13, 4, 5); fold = cloth_folds(P, 1.1, 4)
        if o["shirt"]:
            tw = np.sin((u + y) * 2400); s1 = lambda q, p, w: smooth(w + .0005, w - .0005, np.abs((q / p) % 1 - .5) * p); c = np.broadcast_to(col["top"], P.shape).copy()
            # over the shoulder the stripes follow its seam, or they would close to rings there
            v = y + .40 * np.maximum(np.abs(x) - .06, 0) * smooth(sh - .09, sh - .01, y)
            for q in (u, v): c = mix(c, col["line"], .42 * s1(q + .013, .064, .010)); c = mix(c, col["dark"], .62 * s1(q - .014, .064, .0062) * (.85 + .15 * tw)); c = mix(c, col["rust"], .55 * s1(q + .013, .064, .0016))
            h1 = .00006 * tw + fold; pl = fr * (np.abs(x) < .0165) * (y < ry); c = c * (1 - .16 * smooth(.0015, .0005, np.abs(np.abs(x) - .0165)) * fr * (y < ry))[..., None]; h1 = h1 + .0007 * pl
            px, py = np.abs(x) - .072, y - (sh - .155); pk = np.maximum(np.abs(px) - .040, np.abs(py) - .042 - .010 * smooth(.04, .0, np.abs(px)) * (py < 0)); fl = np.maximum(np.abs(px) - .042, np.abs(py - .034) - .011 - .010 * smooth(.04, .0, np.abs(px)) * (py < .034))
            for q in (pk, fl): c = c * (1 - .30 * smooth(.0014, .0004, np.abs(q)) * fr)[..., None]; h1 = h1 - .0010 * smooth(.0016, .0004, np.abs(q)) * fr
            yk = np.abs(y - sh + .055 + .25 * np.maximum(.03 - np.abs(x), 0)) * np.where(fr, 9, 1); c = c * (1 - .22 * smooth(.0014, .0004, yk))[..., None]; h1 = h1 - .0009 * smooth(.0016, .0004, yk)
            # torn sleeves: pale threads round the arms
            e = edge_dist(P, arms); th = np.arctan2(y - J["l-shoulder"][1], z - J["l-shoulder"][2]); c = mix(c, rgb("f4efe2"), smooth(.010 + .006 * noise(np.stack([th * 30, x * 0, x * 0], -1), 3), .002, e) * .9); h1 = h1 + .0006 * np.sin(th * 160) * smooth(.010, .002, e)
            q, k = P[..., 0], P[..., 1] - 5; c = np.where((i == 3)[..., None], rgb("f3efe6"), c); h1 = np.where(i == 2, 0, h1)
        else:
            c = np.broadcast_to(col["top"], P.shape) * (1 + .10 * n)[..., None]; h1 = .00016 * np.sin(u * 1500) + fold * .8; e = np.minimum(edge_dist(P, arms), edge_dist(P, nk)); tr = smooth(.0105, .0095, e); c = mix(c, col["line"], tr); h1 = h1 + .0006 * tr
            w = .175; cc, a = marks.stamp(c, mark, x / w + .5, (y - (sh - .195)) / w + .5); c = np.where(fr[..., None], cc, c); h1 = h1 + np.where(fr, a, 0) * .0003
        # a day's work
        c = mix(c, c * [.80, .72, .60], np.clip(.55 * smooth(hy + .16, hy, y + .05 * n) * (.45 + n) + .35 * np.exp(-((x + .06) / .05) ** 2 - ((y - sh + .30) / .06) ** 2) * fr * (.6 + n), 0, .5)); c = mix(c, np.clip(c * 1.14 + .02, 0, 1), .5 * smooth(sh - .06, sh + .02, y))
        return c * (1 + .05 * n)[..., None], h1
    pt = paint_trousers(h, col["legs"], yt, end, .5, False, cuff=.016)

    def paint_sock(P, N, i, A):
        x, dn, z = P[..., 0], P[..., 1], P[..., 2]; L_ = leg_axis(h, np.stack([x, np.full_like(x, kn - .15), z], -1).reshape(-1, 3)).reshape(P.shape); th = np.arctan2(z - L_[..., 2], x - L_[..., 0]); rib = np.sin(th * 46); c = np.broadcast_to(col["sock"], P.shape) * (1 - .10 * smooth(.2, -.6, rib) + .05 * noise(P * 200, 3))[..., None]
        a, b = (rgb(q) for q in o["stripes"])
        for at, w, k in ((.011, .0045, a), (.025, .0045, b), (.036, .003, a)): c = mix(c, k, smooth(w + .0006, w - .0006, np.abs(dn - at)))
        return mix(c, c * [.72, .64, .5], np.clip(1.0 * smooth(.20, .33, dn + .04 * fbm(P * 20, 3, 2)), 0, .5)), .0006 * rib + .0007 * np.sin(dn * 1100) * (rib > 0) - .0012 * smooth(.0018, .0005, np.abs(dn - .044))
    D.hide(f(h.v, D.base_w(*ARM)), .016, arms=True)
    boot = footwear(D, "boot", sole=.026, ease=.007, wide=.008, laces=6, paint=work_boot(*(rgb(q) for q in o["boot"]), .7), rough=.65, size=512); socks = long_socks(D, (kn - .062, kn - .115), an + .085, paint_sock)
    g4, paint_hat = felt_hat(h, o); tuck(H, g4)
    D.thin = dict(shoes=.5, top=.62, bottom=.6, socks=.5, hat=.8); hair_pad(H, h); h.extra = [lambda h, D: [horseshoe(h, sp["hair"])]]
    return h, D, H, dict(top=(g2, paint_shirt, 2048), bottom=(g, pt, 512), socks=socks, hat=(g4, paint_hat, 1024), shoes=boot)


def baz_v2_b(): return baz_v2("shed")
