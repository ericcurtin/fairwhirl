# SPDX-License-Identifier: Apache-2.0
"""Light spectators, all grown up: the same body and clothes tools, thinned out, on one mesh with one texture."""
import json, os, time
import numpy as np
from PIL import Image
import bl, body, export, geo, hair, mh, skin
from cast import glasses, golf_shoe, hem_weights, leg_panels, paint_trousers, trousers
from garment import *
from outfit import *
from paint import *
from skin import Part

LIGHT = dict(tone="efb893", light="f7c9a8", warm="d18560", blush="e87e66", lip="cf6f66", shadow="b57a62", src="young_caucasian_female/young_lightskinned_female_diffuse.png")
TAN = dict(tone="d49a6c", light="e0ab7f", warm="ad6b43", blush="c9694c", lip="b0605a", shadow="93603f", src="young_caucasian_male/young_lightskinned_male_diffuse.png")
BROWN = dict(tone="ad744c", light="bd865b", warm="86512f", blush="b05c40", lip="98504a", shadow="74452c", src="young_african_female/young_darkskinned_female_diffuse.png")
DARK = dict(tone="71442c", light="875538", warm="532e1b", blush="8a402b", lip="7d3b38", shadow="46271a", src="young_african_male/young_darkskinned_male_diffuse.png")
EYES = dict(blue=("0f3f63", "2f8fc4", "9fe0f2"), brown=("2a1409", "6b3a18", "b9793c"), green=("2d3f14", "6f9a3c", "c0d986"), grey=("2a3440", "6d8296", "bccbd6"))
WHITE = "f6f3ea"


def P_(gender, age, weight, height, muscle, race, skin_, eye, hair_, col, top, bottom, shoes, hat=None, **k):
    return dict(gender=gender, age=age, weight=weight, height=height, muscle=muscle, race=race, skin=skin_, eye=eye, hair=hair_, col=col, top=top, bottom=bottom, shoes=shoes, hat=hat, **k)


HAIR = dict(brown=("3b2414", "6b4428", "9c6b42"), black=("0d0b0c", "231d1f", "4a4144"), white=("b3aea6", "e2dfd8", "fbf9f4"), ginger=("7a2f10", "b9551f", "e58a45"), blond=("a8722f", "e2b65f", "ffe7a6"), grey=("5f5d5b", "908d89", "c2bfba"), dark=("20130d", "3f281b", "6d4a33"))
W, M = 0, 1
PEOPLE = {
    1: P_(W, .55, .5, .55, .5, "caucasian", LIGHT, "green", "bob", "brown", ("dress", "dots", "f7c93e", WHITE), ("skirt", .30), WHITE, ("sun", "ecd9a4", "e2584a"), happy=.6),
    2: P_(M, .76, .95, .5, .5, "caucasian", TAN, "blue", "short", "white", ("shirt", "flowers", "2a8fbd", "fff3d6"), ("shorts", "d9c49a"), "8d6b45", ("panama", "f3ead2", "2b4a66"), happy=.8, belly=.03),
    4: P_(W, .86, .62, .38, .4, "caucasian", LIGHT, "grey", "bun", "white", ("polo", "plain", "b79be0", WHITE), ("trousers", "f1ede2"), "c9b8e6", None, happy=.7),
    5: P_(M, .56, .55, .68, .75, "african", DARK, "brown", "crop", "black", ("polo", "hoops", "f28a2e", "fff1da"), ("shorts", "22355c"), WHITE, None, happy=.9, open=1),
    7: P_(M, .64, .68, .5, .5, "asian", BROWN, "brown", "short", "black", ("shirt", "check", "e8f0dc", "3f8f5c"), ("trousers", "d8c7a0"), "6b4a30", None, happy=.6, stubble=.75, stubble_col="1d1614"),
    8: P_(W, .70, .82, .48, .5, "african", DARK, "brown", "puff", "black", ("dress", "leaves", "ff6f61", "ffd98a"), ("skirt", .22), "e8b23c", None, happy=.9, open=1),
    10: P_(M, .90, .35, .55, .4, "caucasian", LIGHT, "blue", "short", "white", ("vest", "argyle", "8c2f3c", "e8c98a"), ("trousers", "8b8d93"), "5a3a26", ("flat", "6f6a5c", "a39a82"), happy=.5),
    11: P_(W, .47, .48, .62, .6, "caucasian", TAN, "brown", "long", "dark", ("tank", "stripes", "fff6ee", "f07fa0"), ("shorts", "5f86b5"), WHITE, None, happy=.8, shades=1),
    12: P_(M, .58, .85, .6, .7, "caucasian", LIGHT, "green", "short", "ginger", ("tee", "sun", "1f9a96", "ffd257"), ("shorts", "8a8f7a"), "4a5a66", ("bucket", "f0c04a", "d99a24"), happy=.9, stubble=.95, stubble_col="8a3d16", belly=.015),
    # Crappy's own fans
    21: P_(M, .60, .90, .60, .7, "caucasian", LIGHT, "blue", "short", "ginger", ("tee", "team", "0f6a72", "f27a21"), ("trousers", "4a5a78"), "8d6b45", None, happy=1.0, open=1, belly=.05, stubble=1.0, stubble_col="8a4a20", paint=("0f6a72", "f7edd6")),
    23: P_(M, .50, .45, .66, .6, "african", DARK, "brown", "crop", "black", ("tee", "team", "0f6a72", "f27a21"), ("trousers", "3a3f4a"), WHITE, ("cap", "f27a21", "f7edd6"), happy=1.0, open=1, paint=("f7edd6", "f27a21")),
    # and the people in the golfers' stories
    24: P_(W, .92, .72, .30, .4, "caucasian", LIGHT, "blue", "bun", "white", ("dress", "flowers", "8fb7e6", "fff3d6"), ("skirt", .18), "7a5a3a", None, happy=1.0, name="gran"),
    25: P_(M, .72, .30, .74, .35, "caucasian", LIGHT, "grey", "short", "black", ("vest", "plain", "3a3a42", "8a2f3c"), ("trousers", "2f2f36"), "1d1d22", ("flat", "35353d", "4a4a54"), happy=-.4, name="lapp"),
    26: P_(M, .60, .42, .70, .7, "caucasian", TAN, "blue", "short", "blond", ("polo", "plain", "fdfdfb", "c9a24a"), ("trousers", "fbfaf6"), "ffffff", ("visor", "ffffff", "c9a24a"), happy=.1, name="vane"),
    27: P_(M, .84, .62, .50, .5, "african", DARK, "brown", "crop", "white", ("vest", "argyle", "5f7a3a", "e8c98a"), ("trousers", "8a7a5a"), "5a3a26", ("bucket", "b9a26a", "6f5a30"), happy=.5, name="duffy"),
    28: P_(M, .74, .80, .42, .4, "caucasian", LIGHT, "grey", "short", "grey", ("polo", "plain", "2b3a5c", "d9c49a"), ("trousers", "b9b4a6"), "3a2a1c", ("panama", "f3ead2", "2b3a5c"), happy=-.3, name="pomfret"),
}


def spec(i):
    p = PEOPLE[i]; g = p["gender"]; r = np.random.default_rng(i * 7)
    hp = p["happy"]
    mood = {"mouthSmileLeft": .35 + .35 * hp, "mouthSmileRight": .35 + .35 * hp, "cheekSquintLeft": .3 * hp, "cheekSquintRight": .3 * hp, "browInnerUp": .4, "browOuterUpLeft": .3 * hp, "browOuterUpRight": .3 * hp}
    if p.get("open"): mood.update(jawOpen=.42, mouthUpperUpLeft=.35, mouthUpperUpRight=.35)
    d = {"eye-scale-incr": 1.0, "eye-height2-incr": .4, "nose-scale-vert-decr": .3, "mouth-angles-up": .5, "head-scale-vert-decr": .25, "cheek-volume-incr": r.uniform(.2, .6),
         ("head-round", "head-oval", "head-square")[i % 3 if g else i % 2]: .5}
    if g: d.update({"nose-scale-horiz-incr": r.uniform(0, .5), "nose-volume-incr": r.uniform(0, .5), "chin-width-incr": r.uniform(0, .4)})
    else: d.update({"nose-point-width-decr": .5, "nose-scale-horiz-decr": .3, "chin-width-decr": .4, "nose-point-up": r.uniform(.1, .4)})
    if p["age"] > .8: d["ear-scale-incr"] = .3
    bc = rgb(HAIR[p["col"]][1]) * (.8 if p["col"] != "white" else 1)
    brow = [(.18, .26, .05), (.42, .35, .06), (.68, .34, .048), (.9, .21, .012)] if g else [(.22, .3, .036), (.44, .38, .042), (.66, .38, .034), (.86, .26, .008)]
    look = dict(p["skin"], blush_k=.45, lip_k=.8 if not g else .5, liner_k=.95, liner=.0032 if not g else .002, shadow_k=.35, detail=.35 if p["age"] < .8 else .8, iris=.66, pupil=.42, eye=EYES[p["eye"]],
                scalp=HAIR[p["col"]][0], scalp_k=.9, rough=.6, limb=.42, extra=brow_paint(brow, bc))
    for k in ("stubble", "stubble_col", "freckles"):
        if k in p: look[k] = p[k]
    if "paint" in p: look["extra"] = face_paint(*p["paint"], look["extra"])
    if p["age"] > .8 and not g: look["src"] = "old_caucasian_female/old_lightskinned_female_diffuse.png"
    if p["age"] > .8 and g: look["src"] = "old_caucasian_male/old_lightskinned_male_diffuse.png"
    return dict(macro=dict(gender=g, age=p["age"], muscle=p["muscle"], weight=p["weight"], height=p["height"], proportions=.6, cup=.35, firm=.6, race={p["race"]: 1.0}),
                detail=d, style=dict(head=1.27, eye=1.40, hand=1.04, foot=1.12, eye_open=.0), mood=mood, look=look, seed=i)


def face_paint(c1, c2, nxt):
    """Two halves in the team's colours, a bit smeared."""
    a, b = rgb(c1), rgb(c2)

    def f(h, D, c, P, N, q):
        X, Y = q[..., 0], q[..., 1]; n = .12 * noise(P * 240, 6); k = smooth(-1.75, -1.55, Y + n) * smooth(1.25, 1.05, Y + n) * smooth(1.25, 1.1, np.abs(X) + n) * (q[..., 2] > -1.1)
        k = k * (1 - smooth(.42, .34, np.hypot((np.abs(X) - .5) * 1.0, Y * 1.5))) * (1 - smooth(.42, .34, np.hypot(X * .8, (Y + 1.02) * 1.8)))
        return nxt(h, D, mix(c, np.where((X > 0)[..., None], a, b), .88 * k), P, N, q)
    return f


def brow_paint(pts, col):
    x, y, w = np.array(pts).T

    def f(h, D, c, P, N, q):
        X, Y = np.abs(q[..., 0]), q[..., 1]
        d = np.abs(Y - np.interp(X, x, y)) / np.interp(X, x, w) + 6 * np.maximum(np.maximum(x[0] - X, X - x[-1]), 0) / .1
        return mix(c, col, .92 * smooth(1.15, .75, d + .2 * noise(P * 900, 4)) * (q[..., 2] > -.6))
    return f


# hair

def hang(H, az, el, L, w, out=.012, n=5, col=None, flick=.0, seg=2):
    """A wide lock that hangs from the head."""
    sk = H.sk; d = hair.direction(np.float64(az), np.float64(el)); p0 = sk.at(d[None], out)[0]
    r = np.array([d[0], 0, d[2]]); r /= np.linalg.norm(r); t = np.linspace(0, 1, n); P = []
    R0 = np.linalg.norm((p0 - sk.C) * [1, 0, 1])
    for u in t:
        y = p0[1] - L * u; e = np.degrees(np.arctan2(y - sk.C[1], R0))
        q = sk.C + r * max(R0 + .012 * np.sin(np.pi * u) + flick * u ** 3, .06); q[1] = y; P.append(q)
    d1 = hair.direction(np.float64(az), np.float64(el + 30)); P = np.array([sk.at(d1[None], out * .8)[0]] + P); n += 1
    N = np.tile(r, (n, 1)); N[0] = d1; N[1] += d; N /= np.linalg.norm(N, axis=1, keepdims=True)
    H.lock(P, N, w, .22, col, seg=seg, prof=lambda t: smooth(-.8, .15, t) * (1 - .62 * smooth(.6, 1.02, t)))


def ball(H, c, R, ax, n=9, m=5, bump=.0):
    a = np.arange(n) * 2 * np.pi / n; el = np.radians(np.linspace(-80, 85, m)); S1 = np.cross(ax, [1, .1, 0]); S1 /= np.linalg.norm(S1); S2 = np.cross(ax, S1)
    V = np.array([c + R * (1 + bump * H.rng.uniform(-1, 1)) * (np.cos(e) * (np.cos(t) * S1 + np.sin(t) * S2) + np.sin(e) * ax) for e in el for t in a])
    F = geo.grid(m, n, True); f = F[2 * n]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - c) < 0: F = [q[::-1] for q in F]
    uv = [np.array([(H.CAP * (.05 + .8 * ((j + a_) / n)), .3 + .6 * (i + b_) / m) for b_, a_ in ((0, 0), (0, 1), (1, 1), (1, 0))]) for i in range(m - 1) for j in range(n)]
    H._add(V, F, uv, H.head(len(V)), c)


def low_hair(h, kind, g):
    H = hair.Hair(h); sk = H.sk; r = H.rng; ln = hair.line(hair.HAIRLINE_M if g else hair.HAIRLINE_F)
    D = lambda a, e: hair.direction(np.float64(a), np.float64(e))
    cap = lambda tie, lift=.010, **k: H.cap(ln, tie, cols=26, rows=6, lift=lift, ridge=k.pop("ridge", .003), k=13, stop=k.pop("stop", .96), **k)
    if kind == "crop": cap((180, 70), .006, ridge=.0)
    elif kind == "short":
        cap((165, 66), .012, puff=.006)
        C = D(165, 66)
        for az in np.r_[np.linspace(-58, 58, 9), np.linspace(75, 285, 9)]:
            a = (az + 180) % 360 - 180; fr = abs(a) < 65; e = float(ln(a)) + (16 if fr else 14)
            def flow(d, t, fr=fr): f = d * (C @ d) - C; return f / np.linalg.norm(f) + np.array([.5 if fr else 0, -.5, 0])
            H.scalp_lock(a + r.uniform(-4, 4), e, .058 if fr else .046, .034, flow, n=4, seg=2, lift=(.010, .019, .010), thick=.25, prof=lambda t: smooth(-.8, .2, t) * (1 - .85 * smooth(.45, 1.02, t)))
    elif kind in ("bob", "long"):
        cap((180, 78), .013, puff=.006); L = .15 if kind == "bob" else .27
        for i, az in enumerate(np.linspace(58, 302, 13)):
            a = (az + 180) % 360 - 180; b = smooth(80, 130, abs(a))
            hang(H, a, 24, (L + (.05 + (.05 if kind == "long" else 0)) * b) * r.uniform(.93, 1.05), .066, .014, flick=-.012 if kind == "bob" else .008, n=5, seg=2)
        for g_, a in ((1, 40), (-1, 28), (-1, 46)):
            def flow(d, t, g_=g_): return np.array([g_ * 1.0, -.75, 0])
            H.scalp_lock(g_ * a * .6, 52, .11, .045, flow, n=5, seg=2, lift=(.012, .018, .014), thick=.22)
    elif kind == "bun":
        cap((180, 48), .010, puff=.006); T = D(180, 48); ball(H, sk.at(T[None], .022)[0], .042, np.array([0, .7, -.7]))
    elif kind == "puff":
        cap((180, 58), .007); ax = np.array([0, .84, -.54]); ax /= np.linalg.norm(ax); c = sk.at(D(180, 58)[None], .01)[0] + ax * .062; ball(H, c, .104, ax, 11, 7, .05)
        ga = np.pi * (3 - 5 ** .5)
        for i in range(30):
            y = 1 - 1.7 * (i + .5) / 30; q = np.sqrt(1 - y * y); d = q * np.cos(i * ga) * np.array([1, 0, 0]) + q * np.sin(i * ga) * np.cross(ax, [1, 0, 0]) + y * ax
            t1 = np.cross(d, r.normal(size=3)); t1 /= np.linalg.norm(t1); u = np.linspace(-1, 1, 4)
            P = c + d * (.098 + .012 * (1 - u ** 2))[:, None] + t1 * (u * .034)[:, None]; H.lock(P, np.tile(d, (4, 1)), .056, .30, i % 4, seg=2, C=c)
    elif kind == "tails":
        cap((180, 30), .010)
        for s in (1, -1):
            p = sk.at(D(s * 108, 22)[None], .012)[0]
            for k in range(4):
                a = k * np.pi / 2; t = np.linspace(0, 1, 6); o = np.array([np.cos(a), 0, np.sin(a)])
                P = p + np.stack([s * (.05 * np.sin(np.pi * t * .8) + .02 * t), .02 * np.sin(np.pi * t) - .17 * t, -.02 * t], 1) + o * (.022 * np.sin(np.pi * np.clip(t * .9 + .08, 0, 1)))[:, None]
                H.lock(P, np.tile(o, (6, 1)), .045, .4, k, seg=2, C=P.mean(0))
        for a in (-26, -8, 12, 30): H.scalp_lock(a, 60, .085, .042, lambda d, t: np.array([.25, -1, .2]), n=5, seg=2, lift=(.010, .016, .010), thick=.22)
    return H


# hats

def hat(h, kind, c1, c2):
    """Returns v, F, paint rows (angle, height 0..1, piece) and a painter."""
    sk = h.skull; n = 18; a = np.arange(n) * 360 / n - 180; c = np.cos(np.radians(a)); ey = h.J["l-eye"][1]
    ctr = np.array([0, 0, sk.C[2]]); yf, yb = ey + .088, sk.C[1] + .035
    base = yb + (yf - yb) * (.5 + .5 * c); R = head_ring(sk, a, base, .032 if kind == "visor" else .024); top = sk.top + .022
    ring = lambda k, dy, o=0.0: np.stack([R[:, 0] * k + np.sin(np.radians(a)) * o, base * (1 - dy) + top * dy, ctr[2] + (R[:, 2] - ctr[2]) * k + c * o], 1)
    rows = {"sun": [(1, -.16, .125), (1, -.03, .06), (1, .0, .0), (.98, .45, 0), (.86, .85, 0), (.5, 1.0, 0), (.05, 1.02, 0)],
            "panama": [(1, -.02, .055), (1, .0, .0), (.98, .5, 0), (.90, .98, 0), (.62, 1.02, 0), (.05, .90, 0)],
            "bucket": [(1, -.34, .040), (1, .0, .002), (.96, .55, 0), (.84, .96, 0), (.45, 1.03, 0), (.05, 1.04, 0)],
            "cap": [(1, -.03, 0), (1.0, .35, 0), (.90, .75, 0), (.55, .99, 0), (.05, 1.04, 0)],
            "flat": [(1, 0, 0), (1.08, .25, .012), (1.10, .55, .012), (.85, .85, 0), (.45, .98, 0), (.05, 1.0, 0)],
            "visor": [(1, -.06, .0), (1, .24, .0)]}[kind]
    V = np.concatenate([ring(*q) for q in rows]); A = np.concatenate([np.stack([a, np.full(n, float(i)), np.zeros(n)], 1) for i in range(len(rows))])
    if kind == "flat": V[:, 1] -= .035 * smooth(.02, .13, V[:, 2] - ctr[2]) * (A[:, 1] > 1); V[:, 2] += .012 * (A[:, 1] > 0) * smooth(-.05, .1, V[:, 2] - ctr[2])
    if kind == "sun": V[:, 1] += np.tile(.010 * np.sin(np.radians(a * 3) + 1), len(rows)) * (A[:, 1] == 0)
    F = geo.grid(len(rows), n, True); q = F[(len(rows) - 2) * n + 9 if len(rows) > 2 else 9]; q0 = V[q].mean(0) - ctr - [0, sk.C[1] - .1, 0]
    if np.cross(V[q[1]] - V[q[0]], V[q[2]] - V[q[0]]) @ q0 < 0: F = [f[::-1] for f in F]
    if kind in ("cap", "flat", "visor"):
        m = 9; w = 58; b = np.linspace(-w, w, m); e = np.sqrt(np.clip(1 - (b / w) ** 2, 0, 1)) ** .7; L = .05 if kind == "flat" else .075
        p0 = head_ring(sk, b, yb + (yf - yb) * (.5 + .5 * np.cos(np.radians(b))), .024); P = []
        for t in (0, .5, 1): p = p0 + np.stack([np.sin(np.radians(b)) * .35, -.22 * t - .3 * (b / w) ** 2, np.ones(m)], 1) * (L * e * t)[:, None]; P.append(p)
        P = np.concatenate(P); G = geo.grid(3, m); f = G[m // 2]
        if np.cross(P[f[1]] - P[f[0]], P[f[2]] - P[f[0]])[1] < 0: G = [f[::-1] for f in G]
        F = F + [[i + len(V) for i in f] for f in G]; A = np.concatenate([A, np.stack([np.tile(b, 3), np.repeat([0., .5, 1.], m), np.ones(3 * m)], 1)]); V = np.concatenate([V, P])
    k1, k2 = rgb(c1), rgb(c2)
    nn = len(rows) * n

    def paint(P, N, i, A_):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; hgt = (y - np.interp(np.degrees(np.arctan2(x, z - ctr[2])), a, base)) / (top - yf)
        c = np.broadcast_to(k1, P.shape).copy(); h1 = 0 * x; pk = i == 1
        if kind in ("sun", "panama"):
            wv = np.sin(np.degrees(np.arctan2(x, z - ctr[2])) * 1.6) * np.sin((np.hypot(x, z - ctr[2]) + y) * 900); c = c * (1 + .09 * wv)[..., None]
            rr = np.hypot(x, z - ctr[2]); c = mix(c, k2, (hgt > -.02) * (hgt < .24) * (rr < np.linalg.norm((R - ctr)[:, [0, 2]], axis=1).max() + .004))
        elif kind == "cap":
            c = mix(c, k2, (np.abs(np.arctan2(x, z - ctr[2])) < .55) * (hgt > .02) * (hgt < .75) * ~pk); c = c * (1 - .3 * smooth(.02, .005, np.abs((np.degrees(np.arctan2(x, z - ctr[2])) / 60) % 1 - .5) * .3) * ~pk)[..., None]
            r = np.hypot(x, y - (yf + .030)); th = np.arctan2(y - yf - .030, x); c = mix(c, k1, (z > ctr[2]) * smooth(.021, .019, r) * smooth(-.1, .1, np.sin(3 * th + r * 170)) * ~pk)
        elif kind == "flat":
            c = mix(c, k2, .6 * smooth(-.2, .5, np.sin((x + y) * 700) * np.sin((z - y) * 700))); c = mix(c, rgb("5a2f28"), .5 * smooth(.0022, .001, np.abs((x % .034) - .017))); c = mix(c, rgb("2f3a33"), .5 * smooth(.0022, .001, np.abs(((z + y) % .034) - .017)))
        elif kind == "bucket": c = c * (1 - .18 * smooth(-.4, .4, np.sin(y * 900)) * (hgt < .0))[..., None]; c = mix(c, k2, (hgt > .0) * (hgt < .16))
        elif kind == "visor": c = np.where(pk[..., None], k2, c)
        return c, h1
    g = Garment(h, "hat"); w = rigid(h, len(V)); m0 = [f for f in F if max(f) < nn]; m1 = [[i - nn for i in f] for f in F if max(f) >= nn]
    cen = np.array([V[f].mean(0) for f in m0]); g.add(V[:nn], m0, w[:nn], panel=np.array([min(f) // n for f in m0]) >= (2 if kind in ("sun",) else 1), id=0)
    if m1: g.add(V[nn:], m1, w[nn:], id=1)
    return g, paint


# clothes

def pattern(kind, base, alt, h, D):
    a, b = rgb(base), rgb(alt); sh = h.J["l-shoulder"][1]

    def f(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; u = np.where(np.abs(N[..., 0]) > .75, z, x); c = np.broadcast_to(a, P.shape).copy()
        ta = np.where(on_arm(h, P) & (A["arm"] > .07), sh - A["arm"], y)
        if kind == "stripes": c = mix(c, b, smooth(-.12, .12, np.sin(ta * 2 * np.pi / .050)))
        elif kind == "hoops": c = mix(c, b, smooth(.003, .001, np.abs(((ta - sh) % .16) - .08) - .022))
        elif kind == "check":
            s = lambda q: smooth(-.15, .15, np.sin(q * 2 * np.pi / .042)); c = mix(c, b, .45 * s(u) + .45 * s(ta))
        elif kind == "dots":
            q = np.stack([u / .052, y / .052], -1); q[..., 0] += .5 * (np.floor(q[..., 1]) % 2); r = np.hypot(*(np.moveaxis(q % 1 - .5, -1, 0))); c = mix(c, b, smooth(.27, .23, r))
        elif kind in ("flowers", "leaves"):
            for s0, cs, off in ((.105, b, 0), (.085, mix(a, b, .5) if kind == "leaves" else rgb("ffb14a"), .5)):
                q = np.stack([u / s0 + off, y / s0 + off], -1); k = np.floor(q); k3 = np.concatenate([k, 0 * k[..., :1] + off * 9], -1)
                j = np.stack([noise(k3 * 1.0 + .5, 3), noise(k3 * 1.0 + .5, 8)], -1) * .22; d = q - k - .5 - j; r = np.hypot(d[..., 0], d[..., 1]); th = np.arctan2(d[..., 1], d[..., 0]) + 6 * j[..., 0] * 5
                sh_ = .30 * (.62 + .38 * np.cos(5 * th)) if kind == "flowers" else .42 * np.maximum(np.cos(th), 0) ** 6 + .36 * np.maximum(np.cos(th - 1.1), 0) ** 8 + .36 * np.maximum(np.cos(th + 1.1), 0) ** 8
                c = mix(c, cs, smooth(sh_ + .015, sh_ - .015, r))
                if kind == "flowers": c = mix(c, rgb("f2784b"), smooth(.075, .055, r))
        elif kind == "argyle":
            U, V = u / .075, y / .105; q = np.abs(U % 1 - .5) + np.abs(V % 1 - .5); c = mix(c, b, smooth(.51, .49, q) * (np.floor(U) % 2)); c = mix(c, a * .6, smooth(.51, .49, q) * (1 - np.floor(U) % 2))
        elif kind == "team":  # a home-made copy of the jersey
            cream = rgb("f7edd6"); yk = y - (sh - .045); arm = on_arm(h, P); c = mix(c, cream, smooth(-.002, .002, yk) * ~arm); c = mix(c, b, smooth(.011, .009, np.abs(yk)) * ~arm)
            q = np.abs(y - D.hip - .085); c = mix(c, cream, smooth(.030, .028, q) * ~arm); c = mix(c, b, smooth(.007, .005, np.abs(q - .034)) * ~arm)
            r = np.hypot(x * .9, y - sh + .17); fr = N[..., 2] > .2; c = mix(c, cream, fr * smooth(.070, .068, r)); c = mix(c, rgb("8a5a3a"), fr * smooth(.060, .058, r))
            t = fr * (np.abs(np.abs(x) - .020) < .008 * smooth(-.075, -.02, y - sh + .17)) * (y < sh - .180) * (y > sh - .245); c = mix(c, cream, t * 1.0); c = mix(c, rgb("20140e"), fr * smooth(.009, .007, np.hypot(np.abs(x) - .024, y - sh + .150)))
        elif kind == "sun":
            fr = N[..., 2] > .2; r = np.hypot(x, y - sh + .17); th = np.arctan2(y - sh + .17, x); c = mix(c, b, fr * smooth(.056, .054, r)); c = mix(c, b, fr * (r > .066) * (r < .092) * smooth(.2, .35, np.cos(th * 11)))
            c = mix(c, rgb("fff3d0"), fr * (y < sh - .215) * (np.abs(x) < .11) * smooth(-.2, .2, np.sin(y * 420 + 1.2 * np.sin(x * 90))) * (y > sh - .27))
        return c
    return f


def on_arm(h, P):
    return (h.arm(P.reshape(-1, 3))[1].reshape(P.shape[:-1]) < .095) & (np.abs(P[..., 0]) > h.J["l-shoulder"][0] + .01)


def flare(h, y0, y1, out, n=20, rows=5, ease=.012):
    P = body_points(h); _, c = waist_loop(h, y0, n, ease); a = np.arange(n) * 2 * np.pi / n; d = np.stack([np.sin(a), np.cos(a)], 1); V = []; prev = 0
    r0 = nd.gaussian_filter1d(hull_ring(P, y0, c, n)[0], 1, mode="wrap")
    for i, t in enumerate(np.linspace(0, 1, rows)):
        r = np.maximum(np.maximum(hull_ring(P, max(y0 + (y1 - y0) * t, h.J["l-knee"][1]), c, n)[0] + ease + .004, r0 + ease + out * t ** .9), prev); prev = r
        k = 1 + .10 * t * np.sin(a * 5 + .4) * (out > .05); V.append(np.stack([d[:, 0] * r * k, np.full(n, y0 + (y1 - y0) * t), c[1] + d[:, 1] * r * k], 1))
    V = np.concatenate(V); F = [f[::-1] for f in geo.grid(rows, n, True)]; t = (y0 - V[:, 1]) / (y0 - y1); W_ = np.zeros((len(V), len(h.names)))
    sh = .85 * smooth(0, .8, t); l = smooth(-.08, .08, V[:, 0]); W_[:, h.names.index("pelvis")] = 1 - sh; W_[:, h.names.index("thigh_l")] = sh * l; W_[:, h.names.index("thigh_r")] = sh * (1 - l)
    b = nearest_w(V, D_t(h).v, D_t(h).M @ h.W, 6); k = (1 - smooth(.0, .5, t))[:, None]
    return V, F, b * k + W_ * (1 - k)


def D_t(h):
    if not hasattr(h, "_t0"): h._t0 = tights(h, 0)
    return h._t0


def dress_up(h, p):
    D = Dress(h); kind, pat, c1, c2 = p["top"]; g = Garment(h, "top"); g2 = Garment(h, "bottom"); J = h.J; hip = D.hip; yw = J["spine-4"][1] + .02
    k = h.J["neck"][1] / 1.45  # children are smaller
    La = np.linalg.norm(J["l-elbow"] - J["l-shoulder"]); fem = p["gender"] == 0; f = pattern(pat, c1, c2, h, D); trim = rgb(c2)
    slv = {"tee": La * .62, "polo": La * .68, "shirt": La * .72, "dress": -.004, "tank": -.004, "vest": La * 1.85}[kind]
    hem = yw - .035 if kind == "dress" else (hip + .035 if kind != "vest" else hip + .05)
    s, rest, d, fld = shirt(D, (.070 * k, .070 * k), .012, .05 * k if kind != "tank" else .085 * k, slv, hem, .010 if kind == "dress" else .012, .064 * k + .012 * p["muscle"] * (not fem), .068 * k + .012 * p["muscle"] * (not fem) if slv < La else .046 * k,
                            waist=0 if kind == "dress" else .012, sim=False, level=0, extend=0 if kind in ("dress", "vest") else .045 * k)
    if p.get("belly"):
        y = d[:, 1]; b = np.exp(-((y - yw - .03) / .12) ** 2) * smooth(0, .1, d[:, 2] - J["spine-3"][2]) * (np.abs(d[:, 0]) < .2); d = d + np.outer(b, [0, 0, p["belly"]]); rest = d
    btm = p["bottom"]; short = btm[0] == "shorts"; legs = None
    if btm[0] in ("shorts", "trousers"):
        le = J["l-knee"][1] + .05 * k if short else J["l-ankle"][1] + .02
        s2, d2 = trousers(D, yw + .02, le, .009, .078 * k if not short else 0, (.080 if short else .076) * k, sim=False, low=True, thigh_r=.0)
        if short: ax = leg_axis(h, d2); d2 = tube(d2, ax, np.interp(d2[:, 1], [le, hip - .10], [.086 * k + (.006 if not fem else -.010), .080 * k]), smooth(hip - .04, hip - .12, d2[:, 1]))
        kp = [min(d2[q][:, 1]) < hem + .03 for q in s2.F]; q2 = Sheet(s2.F, s2.M, d2).keep(kp)
        g2.add(q2.v, q2.F, q2.M @ h.W, panel=leg_panels(h, q2), id=0); wl, cl = q2.M @ h.W, rgb(btm[1])
        pt = paint_trousers(h, cl, yw + .02, le, 0, crease=not short)
        fb = lambda P, N, i, A: pt(P, N, i, A)
        d = outside(d, d2, s2.F, .011, yw + .05)
        W_ = hem_weights(d, s.M @ h.W, q2.v, q2.F, wl, hip + .16, hip + .05, parts_of(h, s)[0])
    else:
        L = {"skirt": btm[1], "skirt2": btm[1]}[btm[0]]; own = btm[0] == "skirt2"; y0 = yw + .01; y1 = J["l-knee"][1] + (.06 if not own else .12) * k
        V, F, W2 = flare(h, y0, y1, L * .38, 22, 5, .028 if own else .017); cen = np.array([V[q].mean(0) for q in F]); W_ = s.M @ h.W
        g2.add(V, F, W2, panel=(cen[:, 2] > 0) * 1, id=0); f2 = pattern("plain" if own else pat, btm[2] if own else c1, c2, h, D)
        D.hide(soft_min(y0 - h.v[:, 1], h.v[:, 1] - J["l-knee"][1] - .12), .02)

        def fb(P, N, i, A):
            c = f2(P, N, i, A); y = P[..., 1]; a = np.arctan2(P[..., 0], P[..., 2]); c = mix(c, trim if not own else rgb(c1) * .8, smooth(.002, .0, np.abs(y - y1 - .02) - .005)); c = mix(c, trim * .9 if not own else c, (y > y0 - .028) * (not own))
            return c * (1 + .10 * np.sin(a * 10 + 1.8) * smooth(y0, y1, y))[..., None], .006 * np.sin(a * 10) * smooth(y0, y1, y)
    g.add(d, s.F, W_, rest, panel=top_panels(h, Sheet(s.F, s.M, rest), rest), id=0); D.hide(fld(h.v, D.base_w(*ARM)), .026 if slv > 0 else .010, arms=True); D.under = fld
    nl = [rest[neck_loop(rest, s.F, h)]]; arms = [rest[l] for l in geo.boundary(s.F) if abs(rest[l][:, 0].mean()) > .08]; yn = nl[0][:, 1].min(); collar_ = kind in ("polo", "shirt", "vest")

    def ft(P, N, i, A):
        c = f(P, N, i, A); x, y = P[..., 0], P[..., 1]; en, ea = edge_dist(P, nl), edge_dist(P, arms); fr = N[..., 2] > 0; h1 = cloth_folds2(P)
        if kind == "vest":  # white shirt sleeves and collar around a knitted front
            oa = on_arm(h, P); sl = smooth(.02, .025, A["arm"]) * oa; c = mix(c, rgb(WHITE), sl); c = mix(c, trim * .7, smooth(.006, .004, np.abs(A["arm"] - .016)) * oa)
        w = .030 if collar_ else .011
        if kind != "shirt" or pat == "check": c = mix(c, rgb(WHITE) if kind in ("vest", "polo") else trim, smooth(w + .001, w - .001, en)); c = c * (1 - .25 * smooth(.0022, .0008, np.abs(en - w)))[..., None]
        else: c = c * (1 - .3 * smooth(.0022, .0008, np.abs(en - w)))[..., None]
        if kind in ("polo", "tee"): c = mix(c, trim, smooth(.013, .011, ea) * .9)
        if collar_:
            pl = fr * (y > (yn - .11 if kind != "shirt" else -9)); c = c * (1 - .22 * smooth(.0022, .0008, np.abs(np.abs(x) - .015)) * pl)[..., None]
            by = ((y - yn) % .045) - .022; c = mix(c, rgb("fffaf0") if kind != "polo" else trim, smooth(.0055, .0045, np.hypot(x, by)) * pl * (y < yn - .01))
        return c, h1
    return D, g, ft, g2, fb


def cloth_folds2(P): return .006 * fbm(np.stack([P[..., 0] * 12, P[..., 1] * 7, P[..., 2] * 12], -1), 3, 4)


# hands

CURL = dict(index=(16, 30, 16), middle=(22, 36, 20), ring=(28, 40, 22), pinky=(32, 42, 24))    # degrees at each joint


def ease_hands(p, bones, names):
    """Fingers of a hand at ease: side by side and half closed, so that it can hold something. They have no bones in the game."""
    import cast
    A = np.repeat(np.eye(4)[None], len(names), 0)
    for f in [k for k in names if k.split("_")[0] in CURL]:    # few corners are left of them, and gaps between: thicker
        h, d = bones[f]["head"], bones[f]["tail"] - bones[f]["head"]; d = d / np.linalg.norm(d); o = p.v - h
        p.v = p.v + p.W[:, names.index(f)][:, None] * .35 * (o - np.outer(o @ d, d))
    def about(M, at, axis, deg):
        R = body.rot(axis, np.radians(deg)); T = np.eye(4); T[:3, :3] = R; T[:3, 3] = at - R @ at
        return T @ M
    for sd in "lr":
        b = lambda f, i: bones[f"{f}_0{i}_{sd}"]; way = lambda f, i: b(f, i)["tail"] - b(f, i)["head"]
        a, c = b("index", 1)["head"] - bones["hand_" + sd]["head"], b("pinky", 1)["head"] - bones["hand_" + sd]["head"]
        mid = b("middle", 1)["head"] - bones["hand_" + sd]["head"]; n = np.cross(a, c); n *= -np.sign(n[1]) / np.linalg.norm(n); mid -= n * (mid @ n); mid /= np.linalg.norm(mid)
        for f, deg in CURL.items():
            M = np.eye(4); d = way(f, 1); d = d - n * (d @ n); off = np.degrees(np.arctan2(np.cross(d, mid) @ n, d @ mid))
            for i in (1, 2, 3):
                h = M[:3, :3] @ b(f, i)["head"] + M[:3, 3]
                if i == 1: M = about(M, h, n, 1.1 * off)
                M = about(M, h, np.cross(mid, n), deg[i - 1]); A[names.index(f"{f}_0{i}_{sd}")] = M
        M = np.eye(4); u = way("thumb", 1); u = u - n * (u @ n) - mid * (u @ mid); u /= np.linalg.norm(u)
        for i, (over, bend) in enumerate(((30, 12), (0, 16), (0, 20)), 1):    # the thumb comes round to face the first finger
            h = M[:3, :3] @ b("thumb", i)["head"] + M[:3, 3]
            M = about(M, h, np.cross(u, n), over) if over else M
            M = about(M, h, np.cross(u, mid + .5 * n), bend); A[names.index(f"thumb_0{i}_{sd}")] = M
    B = np.einsum("vb,bij->vij", p.W, A)
    p.v = np.einsum("vij,vj->vi", B[:, :3, :3], p.v) + B[:, :3, 3]
    N = np.einsum("vij,vj->vi", B[:, :3, :3], p.n); p.n = N / np.linalg.norm(N, axis=1, keepdims=True)


# one mesh, one picture

RECT = dict(skin=(0, 0, 640, 640), top=(640, 0, 384, 384), bottom=(0, 640, 384, 384), shoes=(384, 640, 256, 256), hair=(640, 384, 256, 256), hat=(640, 640, 256, 256), eyes=(896, 384, 128, 128), mouth=(896, 512, 128, 128), glasses=(896, 640, 128, 128))
LIMIT = dict(skin=1560, top=560, bottom=400, shoes=250, eyes=160, mouth=90, hat=230, glasses=110)


def merge(parts, h, size=1024):
    im = np.ones((size, size, 3)) * .5; V, F, U, W_, N, n = [], [], [], [], [], 0
    for p in parts:
        x, y, w, q = RECT[p.name]; c = p.mat["color"]
        if p.mat.get("normal") is not None: c = c * (.55 + .45 * smooth(.55, 1.0, p.mat["normal"][..., 2:3] * 2 - 1))
        im[y:y + q, x:x + w] = np.asarray(Image.fromarray((np.clip(c, 0, 1) * 255).astype(np.uint8)).resize((w, q), Image.LANCZOS), float) / 255
        f = lambda u: np.stack([(x + np.clip(u[:, 0], .004, .996) * w) / size, 1 - (y + (1 - np.clip(u[:, 1], .004, .996)) * q) / size], 1)
        V.append(p.v); U += [f(np.asarray(u)) for u in p.uv]; F += [[i + n for i in g] for g in p.F]; W_.append(p.W); n += len(p.v)
        N.append(getattr(p, "n", None) if getattr(p, "n", None) is not None else geo.vnormals(p.v, p.F))
    o = Part("person", np.concatenate(V), F, U, np.concatenate(W_), {}, dict(color=im, rough=.8, double=True, q=90)); o.n = np.concatenate(N)
    return o


def merge_bones(p, bones, names):
    """Fingers go into the hands, twist bones into their limbs, eyes into the head."""
    keep = {}; to = {}
    for k in names:
        b = k.split("_")
        if b[0] in ("thumb", "index", "middle", "ring", "pinky"): to[k] = "hand_" + b[-1]
        elif "twist" in k: to[k] = f"{b[0]}_{b[-1]}"
        elif b[0] == "eye": to[k] = "head"
        else: to[k] = k; keep[k] = bones[k]
    ks = list(keep); W_ = np.zeros((len(p.W), len(ks)))
    for i, k in enumerate(names): W_[:, ks.index(to[k])] += p.W[:, i]
    p.W = W_
    return keep


def count(p): return sum(len(f) - 2 for f in p.F)


def fit(p, n, keep=None, sym=False):
    c = count(p)
    if c <= n: return p
    return skin.thin(p, n / c, keep, sym)


def build(i, out, tmp):
    t0 = time.time(); bl.clear(); p = PEOPLE[i]; sp = spec(i); h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h); look = dict(sp["look"])
    look["scalp_zone"] = hair.scalp_zone(hair.line(hair.HAIRLINE_M if p["gender"] else hair.HAIRLINE_F))
    H = low_hair(h, p["hair"], p["gender"]); hp = H.part(dict(col=HAIR[p["col"]], root=.3, tip=.2, sheen=.3, seed=i, curl=1.0 if p["hair"] in ("puff", "crop") else 0, round=.6), size=512)
    D, g, ft, g2, fb = dress_up(h, p)
    sc = rgb(p["shoes"]); wh = rgb(WHITE)
    g3, fs, _ = footwear(D, "low", laces=0, thin=True, paint=golf_shoe(sc, sc * .8, sc * .4, wh * .97, saddle=False))
    if p["hat"] and p["hat"][0] != "visor":  # nothing under a hat
        ey = h.J["l-eye"][1]; sk = h.skull; yf, yb = ey + .088, sk.C[1] + .035; q = hp.v - sk.C; y = yb + (yf - yb) * (.5 + .5 * q[:, 2] / np.maximum(np.hypot(q[:, 0], q[:, 2]), 1e-6)) + .006
        k = [any(hp.v[a, 1] < y[a] for a in f) for f in hp.F]; hp.F = [f for f, z in zip(hp.F, k) if z]; hp.uv = [f for f, z in zip(hp.uv, k) if z]
        u = np.unique(np.concatenate(hp.F)); m = {a: b for b, a in enumerate(u)}; hp.v, hp.W, hp.n, hp.F = hp.v[u], hp.W[u], hp.n[u], [[m[a] for a in f] for f in hp.F]
        hp.v[:, 1] = np.minimum(hp.v[:, 1], y[u] + .006)
    D.hide(np.where(D.base_w("foot", "ball", "calf") > .5, h.J["l-ankle"][1] + .004 - h.v[:, 1], -1), 0)
    cl = [("top", g, ft, 512), ("bottom", g2, fb, 512), ("shoes", g3, fs, 512)]
    if p["hat"]: g4, fh = hat(h, *p["hat"]); cl.append(("hat", g4, fh, 512))
    geoms = {k: q.geometry() for k, q, _, _ in cl}
    keep = [f for f in h.bodyF if not all(D.hidden[f])]; ids = np.unique(np.concatenate(keep)); mp = {a: b for b, a in enumerate(ids)}; kf = [[mp[a] for a in f] for f in keep]
    ao = np.ones(len(h.v)); ao[ids] = occlusion(h.v[ids], kf, list(geoms.values()) + [(hp.v, hp.F)], rays=20, dist=.07)
    s = skin.skin(h, D.hidden, look, 1024, ao); hd = s.W[:, h.names.index("head")]; hand = sum(s.W[:, j] for j, b in enumerate(h.names) if b.split("_")[0] in ("hand", "thumb", "index", "middle", "ring", "pinky"))
    e = np.min([np.linalg.norm(s.v - h.ball[q][0], axis=1) / h.ball[q][1] for q in "lr"], 0); fr = smooth(h.skull.C[2] - .01, h.skull.C[2] + .05, s.v[:, 2]) * hd
    q = (s.v - h.skull.eye) / (h.J["l-eye"][0] - h.J["r-eye"][0]); mo = smooth(.62, .45, np.abs(q[:, 0])) * smooth(.36, .2, np.abs(q[:, 1] + 1.0)) * fr
    if not p.get("open"):  # the inside of a closed mouth is never seen
        b = mh.base(); ft_ = [t for g_, f, t in zip(b["g"], b["f"], b["ft"]) if g_ == "body" and not all(D.hidden[a] for a in f)]; c = [b["vt"][t].mean(0) for t in ft_]
        k = [not ((y[0] < .16 and .54 < y[1] < .65) or (.25 < y[0] < .45 and .16 < y[1] < .37) or (y[0] > .75 and y[1] < .15)) for y in c]; s.F = [f for f, z in zip(s.F, k) if z]; s.uv = [f for f, z in zip(s.uv, k) if z]
    # Few corners are left of an arm: under a sleeve it is thinner, so that none comes through the cloth.
    aw = sum(s.W[:, j] for j, b in enumerate(h.names) if b.startswith(ARM)); f = smooth(.0, .02, D.under(s.v, aw)) * (aw > .3)
    for sd in "lr":
        a, u = h.J[sd + "-shoulder"], h.J[sd + "-elbow"] - h.J[sd + "-shoulder"]; m = s.v[:, 0] * u[0] > 0; c = a + np.clip((s.v - a) @ u / (u @ u), 0, 1)[:, None] * u
        s.v = s.v + (c - s.v) * (.18 * f * m)[:, None]
    parts = [fit(s, LIMIT["skin"], np.clip(np.maximum.reduce([.45 * fr, .82 * smooth(1.9, 1.2, e) * fr, .86 * mo, .22 * hand]), 0, .95), True), fit(skin.eyes(h, look, 12, 512), LIMIT["eyes"])]
    if p.get("open"): parts.append(fit(skin.mouth(h), LIMIT["mouth"]))
    for k, q, fn, size in cl: parts.append(fit(q.finish(size, fn, occlusion(*geoms[k], [(h.v[ids], kf)] + [z for w, z in geoms.items() if w != k], rays=20, dist=.10), name=k), LIMIT[k]))
    if p.get("shades"): parts.append(fit(glasses(h, r=.030, seg=10), LIMIT["glasses"]))
    left = 3480 - sum(map(count, parts)); hq = hp
    if count(hp) > left: hq = fit(hp, left)
    hq.name = "hair"; parts.append(hq); o = merge(parts, h); lo = o.v[:, 1].min(); o.v = o.v - [0, lo, 0]
    B = {k: dict(b, head=b["head"] - [0, lo, 0], tail=b["tail"] - [0, lo, 0]) for k, b in h.bones.items()}
    # Grown-ups differ in height, but by a hand and not by two heads.
    top = h.v[:13380, 1].max() - lo; k = (.45 * top + .55 * (1.88 if p["gender"] else 1.76)) / top; o.v = o.v * k; B = {n: dict(b, head=b["head"] * k, tail=b["tail"] * k) for n, b in B.items()}
    ease_hands(o, B, h.names); B = merge_bones(o, B, h.names); name = "guest_" + p.get("name", f"fan{i - 20}") if i > 20 else f"fan_{i:02d}"; path = f"{out}/{name}.glb"; export.write([o], B, path, f"{tmp}/{name}")
    tri = {q.name: count(q) for q in parts}; print("BUILT", name, count(o), tri, f"{os.path.getsize(path) / 1e6:.2f} MB", len(B), "bones", f"{time.time() - t0:.0f} s")
    os.makedirs(f"{tmp}/info", exist_ok=True); json.dump(dict(tri=tri, height=float(o.v[:, 1].max()), joints={k: [round(float(x), 4) for x in b["head"]] for k, b in B.items()}), open(f"{tmp}/info/{name}.json", "w"), indent=1)
