# SPDX-License-Identifier: Apache-2.0
"""Sculpted heads. The base face is shaped with soft brushes in face units: x to the side, y up, z forward,
the middle between the pupils is the origin and the distance between the pupils is 1."""
import numpy as np
from PIL import Image, ImageDraw
import geo, hair, mh, people


def frame(p):
    j = mh.joints(p); a, b = j["l-eye"], j["r-eye"]
    return (a + b) / 2, a[0] - b[0]


def bend(C, D):
    """The smoothest way (thin plate in space) to move the points C by D."""
    n = len(C); K = np.linalg.norm(C[:, None] - C[None], axis=2); P = np.c_[np.ones(n), C]; w = np.linalg.solve(np.block([[K + 1e-6 * np.eye(n), P], [P.T, np.zeros((4, 4))]]), np.r_[D, np.zeros((4, 3))])
    return lambda x: np.concatenate([np.linalg.norm(q[:, None] - C[None], axis=2) @ w[:n] + np.c_[np.ones(len(q)), q] @ w[n:] for q in np.array_split(x, max(len(x) // 4000, 1))])


def sculpt(strokes):
    """strokes: (kind, centre, radius, amount). kind "move" pushes by amount, "scale" stretches about the centre. Both sides alike."""
    def f(p):
        o, s = frame(p); q = (p - o) / s; near = np.where((np.abs(q[:, 0]) < 2.2) & (q[:, 1] > -3) & (q[:, 1] < 3) & (np.abs(q[:, 2]) < 4))[0]
        x = q[near]
        for kind, c, r, a in strokes:
            if kind == "warp":    # bends the whole face smoothly: points (x, y, z) and how far each goes, both sides alike
                C, D = np.array(c, float), np.array(r, float); m = C[:, 0] != 0; C, D = np.concatenate([C, C[m] * [-1, 1, 1]]), np.concatenate([D, D[m] * [-1, 1, 1]]); e = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1)); x = x + bend(C, D)(x) * ((near < 13380)[:, None] if a else 1) * (e(-2.35, -1.75, x[:, 1]) * e(-2.3, -1.5, x[:, 2]))[:, None]    # ends at the neck and the back of the head; with 1 at the end only the skin goes, the eyeballs stay
                continue
            if kind == "narrow":    # the sides come in by these shares at these heights; the features in the middle keep their size
                yy, r = np.array(c, float).T; ax = np.abs(x[:, 0]); t = np.clip((ax - .50) / .42, 0, 1); x = x.copy(); x[:, 0] *= 1 - np.interp(x[:, 1], yy, r) * t * t * (3 - 2 * t) * np.clip((x[:, 2] + 1.9) / .5, 0, 1) * (near < 13380)
                continue
            if kind == "long":    # everything at these heights goes up or down by this much
                yy, r = np.array(c, float).T; x = x.copy(); x[:, 1] += np.interp(x[:, 1], yy, r) * np.clip((x[:, 2] + 1.1) / .8, 0, 1)
                continue
            if kind == "taper":    # below the mouth the sides come in by these shares at these heights: an oval, no jaw. The middle and the neck stay
                yy, r = np.array(c, float).T; ax = np.abs(x[:, 0]); lo = np.interp(x[:, 1], [-1.6, -1.05], [.10, .42]); t = np.clip((ax - lo) / .34, 0, 1); x = x.copy()
                x[:, 0] *= 1 - np.interp(x[:, 1], yy, r) * t * t * (3 - 2 * t) * np.clip((x[:, 2] + 1.1) / .5, 0, 1) * (near < 13380)
                continue
            if kind == "width":    # the outline from the front: half widths at heights; r: (height, how far back the outline is looked for)
                yy, hw = np.array(c, float).T; g = np.linspace(yy[0], yy[-1], 40); now = np.array([np.abs(x[(np.abs(x[:, 1] - v) < .06) & (x[:, 2] > np.interp(v, *(np.array(r, float).T if np.ndim(r) else ([-1.5, -1.3, -1.1, -.8], [-.3, -.5, -.75, -.9])))) & (near < 13380), 0]).max() for v in g])
                k = np.convolve(np.pad(np.interp(g, yy, hw) / now, 3, "edge"), np.ones(7) / 7, "valid"); w = (np.clip((x[:, 2] + 1.7) / .6, 0, 1) * np.clip((-.05 - x[:, 1]) / .3, 0, 1) * np.clip((x[:, 1] + 2.6) / .7, 0, 1)); x = x.copy(); x[:, 0] *= 1 + (np.interp(x[:, 1], g, k) - 1) * w
                continue
            c, r, a = (np.broadcast_to(np.asarray(k, float), 3) for k in (c, r, a)); d = np.zeros_like(x); sides = (1, -1) if c[0] else (1,); sm = 0
            if kind in ("soft", "skin"):    # evens the skin out, amount: how many times. "skin" leaves the teeth and the eyeballs alone
                w = sum(np.exp(-(((x - c * [g, 1, 1]) / r) ** 2).sum(1)) for g in sides).clip(0, 1)[:, None]; y = q.copy(); L = geo.lap(mh.base()["f"], len(p))[near]
                for _ in range(int(a[0])): y[near] = x; x = x + .5 * w * (L @ y - x) * (1 if kind == "soft" else (near < 13380)[:, None])
                continue
            for g in sides:
                m = np.array([g, 1, 1]); e = (x - c * m) / r; w = np.exp(-(e ** 2).sum(1))[:, None]; sm = sm + w
                d += w * (a * m if kind == "move" else (x - c * m) * (a - 1))
            x = x + d / np.maximum(sm, 1) if len(sides) > 1 else x + d
        p = p.copy(); p[near] = x * s + o
        return p
    return f


def fit(strokes):
    """Body shape. strokes: (kind, joint, offset, radius, amount) in metres, both sides alike. Arms and joints stay where they are."""
    def f(p):
        W, n = mh.weights(); J = mh.joints(p); arm = W[:, [i for i, b in enumerate(n) if b.startswith(("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky"))]].sum(1)
        free = 1 - np.clip(arm * 1.3, 0, 1); free[np.concatenate([i for k, i in mh.groups().items() if k.startswith("joint-")])] = 0; p = p.copy()
        for kind, j, o, r, a in strokes:
            c = J[j] * [0 if o[0] == 0 else 1, 1, 1] + np.array(o, float); r, a = np.array(r, float), np.array(a, float); d = np.zeros_like(p); sm = 0
            for g in (1, -1) if o[0] or c[0] else (1,):
                m = np.array([g, 1, 1]); e = (p - c * m) / r; w = np.exp(-(e ** 2).sum(1))[:, None]; sm = sm + w; d += w * (a * m if kind == "move" else (p - c * m) * (a - 1))
            p += d / np.maximum(sm, 1) * free[:, None]
        return p
    return f


def lips(h, d, want):
    """Bends a mouth to drawn curves. d: offsets of every vertex. want: curves in face units from the front, from the middle to the corner:
    top and low are the outer edges of the lips, up and down the edges of the opening, each a list of (x, y, further forward);
    also `cheek` and `chin`, the move of the apples and the chin. Upper and lower lip bend apart."""
    b = mh.base(); n = 13380; o = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; q = (h.v[:n] - o) / s; now = q + d[:n] / s
    if not hasattr(h, "lip_at"):
        uv = np.full((n, 2), -1.0)
        for f, t, g in zip(b["f"], b["ft"], b["g"]):
            if g == "body": uv[f] = b["vt"][t] * [2048, -2048] + [0, 2048]
        i, j = mh.face_unit("jawOpen"); jaw = np.zeros(n); jaw[i[i < n]] = np.linalg.norm(j[i < n], axis=1); h.lip_at = uv, np.clip((jaw / jaw.max() - .30) / .25, 0, 1)
    uv, jaw = h.lip_at; near = np.linalg.norm((q - [0, -1.05, .3]) / [1.15, .95, 1.6], axis=1); I = np.where(near < 1)[0]; edge = lambda t: 31 * np.sqrt(max(1 - abs(t) ** 2.6, 0))
    def vert(px, t, side, low):
        c = np.linalg.norm((uv - [px, 1060 + side * 47 * t]) * [1, .8], axis=1) + 50 * ((jaw > .5) != low) * (t < .93) + (300 * np.abs(q[:, 0]) if t == 0 else 0); return int(np.argmin(c))
    sg = 1 if q[vert(1845, .5, 1, False), 0] > 0 else -1; C = {0: {}, 1: {}}; wide = abs(q[vert(1863, 1.0, 1, False), 0])
    for low, (outer, inner) in enumerate((("top", "up"), ("low", "down"))):
        for name, px in ((outer, lambda t: 1863 + (1 if low else -1) * edge(t)), (inner, lambda t: 1863 + (2.5 if low else -2.5))):
            x, y, z = np.array(want[name], float).T
            for t in (0, .22, .45, .68, .86, 1.0):
                for side in (1, -1) if t else (1,):
                    v = vert(px(t), t, sg, bool(low)); v = v if side > 0 else int(I[np.argmin(np.linalg.norm(q[I] - q[v] * [-1, 1, 1], axis=1) + 9 * ((jaw[I] > .5) != bool(low)) * (t < .93))]); X = abs(q[v, 0]) / wide * x[-1] if t < .8 else np.interp(t, np.linspace(0, 1, len(x)), x); C[low][v] = np.array([side * X, np.interp(X, x, y), now[v, 2] + np.interp(X, x, z)]) - now[v]    # what lies at half the width stays there
    still = [((0, -.60, .7), 0), ((.30, -.55, .4), "crease"), ((.62, -.42, .25), "cheek"), ((.98, -.40, -.3), 0), ((.98, -.95, -.4), 0), ((.80, -1.35, -.4), 0), ((.40, -1.62, .1), "chin"), ((0, -1.62, .45), "chin"), ((0, -2.0, -.3), 0)]
    still += [((.76, -.84, .1), "fold")] if "fold" in want else []
    U = np.where(uv[:, 0] >= 0)[0]
    for c, k in still:
        for g in (1, -1) if c[0] else (1,): v = int(U[np.argmin(np.linalg.norm(q[U] - np.array(c) * [g, 1, 1], axis=1))]); C[0][v] = C[1][v] = np.array(want.get(k, (0, 0, 0)), float) * [g, 1, 1]
    out = np.zeros((2, len(I), 3)); whole = out.copy(); phi = lambda r: np.sqrt(r * r + want.get("round", .06) ** 2)
    for low in (0, 1):
        k = np.array(list(C[low])); D = np.array([C[low][v] for v in k]); K = phi(np.linalg.norm(q[k][:, None] - q[k][None], axis=2)) + 0 * np.eye(len(k)); P = np.c_[np.ones(len(k)), q[k]]
        w = np.linalg.lstsq(np.block([[K, P], [P.T, np.zeros((4, 4))]]), np.r_[D, np.zeros((4, 3))], rcond=1e-8)[0]; out[low] = phi(np.linalg.norm(q[I][:, None] - q[k][None], axis=2)) @ w[:len(k)] + np.c_[np.ones(len(I)), q[I]] @ w[len(k):]
        if "corner" in want: w = np.linalg.lstsq(np.block([[K, P], [P.T, np.zeros((4, 4))]]), np.r_[D + d[k] / s, np.zeros((4, 3))], rcond=1e-8)[0]; whole[low] = phi(np.linalg.norm(q[I][:, None] - q[k][None], axis=2)) @ w[:len(k)] + np.c_[np.ones(len(I)), q[I]] @ w[len(k):]
    if "nose" in want:    # this share of the wings' own move stays: a smile does not spread the nose
        a = np.abs(q); k = want["nose"] + (1 - want["nose"]) * np.clip(np.linalg.norm((a - [.17, 0, .6]) / [.30, 9, 9], axis=1) - .75 + 3 * np.clip(np.abs(q[:, 1] + .52) - .20, 0, 1) + 2 * np.clip((-.80 - q[:, 1]) / .10, 0, 1), 0, 1)
    e = np.clip((1 - near[I]) / .30, 0, 1); e = (e * e * (3 - 2 * e))[:, None]; d = d.copy(); d[I] += (out[0] * (1 - jaw[I, None]) + out[1] * jaw[I, None]) * e * s
    if "corner" in want:    # so near the corners both lips follow one bend: they meet there. (how wide, how high, rounds of smoothing)
        c = abs(q[vert(1863, 1.0, 1, False)]); w = np.exp(-(((np.abs(q[I]) - c)[:, :2] / want["corner"][:2]) ** 2).sum(1) ** 2)[:, None] * (uv[I, :1] >= 0); d[I] = d[I] * (1 - w) + whole.mean(0) * s * w
    if "nose" in want: d[:n] = np.where(k[:, None] < 1, d[:n] * k[:, None], d[:n])
    if "calm" in want:    # the cheek under the eye rises as one soft form, without a crease
        a = np.abs(q); w = (np.exp(-(((a - [.64, -.36, 0]) / [.36, .22, 9]) ** 2).sum(1)) * np.clip((-.17 - q[:, 1]) / .08, 0, 1) * (q[:, 2] > 0) * (uv[:, 0] >= 0))[:, None]; L = geo.lap(b["f"], len(h.v))[:n][:, :n]; w = w * (np.asarray(L.sum(1)).ravel() > .99)[:, None]
        for _ in range(int(want["calm"])): d[:n] += w * (L @ d[:n] - d[:n])
    if "calm_out" in want:    # no fine line runs out from the outer corner of the eye
        a = np.abs(q); L = geo.lap(b["f"], len(h.v))[:n][:, :n]; w = (np.exp(-(((a - [.95, .0, 0]) / [.16, .12, 9]) ** 2).sum(1)) * np.clip((a[:, 0] - .79) / .05, 0, 1) * (uv[:, 0] >= 0) * (np.asarray(L.sum(1)).ravel() > .99))[:, None]
        for _ in range(int(want["calm_out"])): d[:n] += w * (L @ d[:n] - d[:n])
    if "even" in want:    # the skin round the corners follows softly, without a seam between the two lips; the lips keep their curves
        lip = np.linalg.norm((uv - [1863, 1060]) / [35, 48], axis=1); w = np.clip((lip - .97) / .12, 0, 1) * np.exp(-(((np.abs(q) - [.55, .98, 0]) / [.34, .34, 9]) ** 2).sum(1)).clip(0, 1); w = np.where(uv[:, 0] < 0, 0, w)[:, None]
        L = geo.lap(b["f"], len(h.v))[:n][:, :n]; t = np.asarray(L.sum(1)).ravel(); w = w * (t > .99)[:, None]
        for _ in range(int(want["even"])): d[:n] += w * (L @ d[:n] - d[:n])
        w = np.clip((lip - .90) / .12, 0, 1) * np.exp(-(np.linalg.norm((np.abs(q) - [.47, 1.02, .3]) / [.15, .12, .3], axis=1) ** 2)) * (uv[:, 0] >= 0) * (t > .99); w = w[:, None]    # and lies flat there: no hook at the corner
        for _ in range(int(want["even"])): now = h.v[:n] + d[:n]; d[:n] += w * (L @ now - now)
        if not hasattr(h, "twin"):
            c, t = geo.cKDTree(h.v[:n]).query(h.v[:n] * [-1, 1, 1]); h.twin = np.where(c < .03 * s, t, np.arange(n)), c < .03 * s
        t, c = h.twin; c = c & (near < 1); d[:n] = np.where(c[:, None], (d[:n] + d[:n][t] * [-1, 1, 1]) / 2, d[:n])    # both sides alike
    if "sleek" in want:    # the lips and what lies behind them bend as one soft form, without a notch
        w = np.exp(-(np.linalg.norm((q - [0, want["low"][0][1], .55]) / [.55, .34, .45], axis=1) ** 4)); L = geo.lap(b["f"], len(h.v))[:n][:, :n]; w = (w * (np.asarray(L.sum(1)).ravel() > .99))[:, None]
        for _ in range(int(want["sleek"])): d[:n] += w * (L @ d[:n] - d[:n])
    if len(want.get("corner", ())) > 2:    # no single point stands out of the corner
        now = h.v[:n] + d[:n]; c = np.array([want["up"][-1][:2]]); L = geo.lap(b["f"], len(h.v))[:n][:, :n]; w = np.exp(-(np.linalg.norm(((np.abs((now - o) / s)[:, :2]) - np.abs(c)) / .055, axis=1) ** 2)) * (uv[:, 0] >= 0) * (np.asarray(L.sum(1)).ravel() > .99)
        for _ in range(int(want["corner"][2])): now = h.v[:n] + d[:n]; d[:n] += w[:, None] * (L @ now - now)
    return d


def smile_line(h, d, want):
    """The soft fold of a smile, laid in last so that no smoothing takes it away."""
    n = 13380; o = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; q = (h.v[:n] - o) / s; uv = h.lip_at[0]
    # the soft fold from the wing of the nose round the corner of the mouth: (how deep, how full the cheek beside it, how wide)
    now = q + d[:n] / s; L = np.array([(.23, -.46), (.32, -.56), (.43, -.66), (.54, -.76), (.62, -.88), (.65, -1.02)]); a = np.abs(now[:, 0]); best = np.full(n, 9.0); side = np.zeros(n); at = np.zeros(n)
    for i, (g, e2) in enumerate(zip(L[:-1], L[1:])):
        t = np.clip(((a - g[0]) * (e2 - g)[0] + (now[:, 1] - g[1]) * (e2 - g)[1]) / ((e2 - g) ** 2).sum(), 0, 1); dx, dy = a - g[0] - t * (e2 - g)[0], now[:, 1] - g[1] - t * (e2 - g)[1]; r = np.hypot(dx, dy); m = r < best; best[m] = r[m]; side[m] = np.sign(dx * -(e2 - g)[1] + dy * (e2 - g)[0])[m]; at[m] = ((i + t) / (len(L) - 1))[m]
    deep, full, wide2 = want["smile_line"]; r = best * side; w = np.sin(np.pi * np.clip(at * .92 + .06, 0, 1)) ** .7 * (uv[:, 0] >= 0) * (now[:, 2] > -.2); d[:n, 2] += s * w * (full * np.exp(-((r - 1.7 * wide2) / (1.3 * wide2)) ** 2) - deep * np.exp(-(r / wide2) ** 2))
    return d


def line_soft(h, d, want):
    """Fills the valley between the lifted cheek and the mouth, in the moved face. Lips, wings of the nose and lids stay as they are."""
    from paint import smooth
    n = 13380; o = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]; P = h.v[:n] + d[:n]; q = (P - o) / s; a, y = np.abs(q[:, 0]), q[:, 1]; it, wide = want["line_soft"]
    L = np.array([(.36, -.42), (.44, -.54), (.54, -.66), (.66, -.80), (.72, -1.0)]); far = np.full(n, 9.0); lip = np.full(n, 9.0)
    for g, e in zip(L[:-1], L[1:]): t = np.clip(((a - g[0]) * (e - g)[0] + (y - g[1]) * (e - g)[1]) / ((e - g) ** 2).sum(), 0, 1); far = np.minimum(far, np.hypot(a - g[0] - t * (e - g)[0], y - g[1] - t * (e - g)[1]))
    for part in ("top", "low"):
        for x, v, _ in want[part]: lip = np.minimum(lip, np.hypot(a - x, y - v))
    m = (.75 * np.exp(-(far / wide) ** 2) * smooth(.045, .13, lip) * smooth(.27, .36, a) * smooth(-.24, -.36, y) * smooth(-.9, -.5, q[:, 2]))[:, None]; S = geo.lap(h.bodyF, n)
    for _ in range(it): P = P + m * (S @ P - P)
    if want.get("inner_soft"):    # no fold from the inner corner of the eye to the bridge
        it, wide = want["inner_soft"]; m = (.6 * np.exp(-(((a - .155) / wide) ** 2 + ((y + .065) / (1.1 * wide)) ** 2)) * smooth(.215, .185, a) * smooth(.0, .15, q[:, 2]))[:, None]
        for _ in range(it): P = P + m * (S @ P - P)
    d = d.copy(); d[:n] = P - h.v[:n]
    return d


def both(**k):
    """The same amount left and right."""
    return {n + s: w for n, w in k.items() for s in ("Left", "Right")}


def fine_lashes(n=(90, 46), seed=4, bare=False, thick=1.0):
    """Alpha of many fine curved lashes in loose groups. Upper lashes in the top half, lower in the bottom half."""
    S = 3; im = Image.new("L", (1024 * S, 512 * S), 0); d = ImageDraw.Draw(im); r = np.random.default_rng(seed); yy, xx = np.mgrid[0:512, 0:1024]
    for k, y0 in enumerate((256, 512)):
        for i in range(n[k]):
            u = (i + r.uniform(-.3, .3)) / n[k]; g = np.sin(i * 2 * np.pi / 4.0)    # every four lean together
            x = 1024 * ((.26 if k == 0 else .3) + (.71 if k == 0 else .66) * u); L = 250 * (r.uniform(.78, 1.0) if k == 0 else r.uniform(.5, .9)) * (.50 + .50 * min(u / .7, 1)) * (1 - .15 * max(u - .9, 0) / .1)
            w = (11 if k == 0 else 9) * thick * r.uniform(.8, 1.2); lean = 34 + 60 * u - 13 * g; q = np.linspace(0, 1, 9)
            c = np.stack([x + lean * q ** 1.6, y0 - L * q], 1); hw = w / 2 * (1 - q) ** .7 + .8
            d.polygon([(a * S, y * S) for a, y in [(a - b, y) for (a, y), b in zip(c, hw)] + [(a + b, y) for (a, y), b in zip(c[::-1], hw[::-1])]], fill=255)
    a = np.asarray(im.resize((1024, 512), Image.LANCZOS), float) / 255; far = np.clip((256 - yy) / 256, 0, 1); a = a * np.where(yy < 256, 1 - .75 * far, .7)
    band = np.clip(1 - far / (.16 + .22 * np.clip(xx / 800, 0, 1)), 0, 1) ** .7 * (yy < 256) * (np.clip((xx - 230) / 130, 0, 1) * np.clip((870 - xx) / 90, 0, 1) if bare else 1)    # a soft dark line at the root
    return np.maximum(a, band)


def open_lashes():
    """fine_lashes with nothing at the inner corner."""
    return fine_lashes((45, 23), bare=True)


def soft_lashes():
    """Many fine lashes along the whole lid, longer outwards, from one soft dark root."""
    return fine_lashes((84, 23), thick=1.25)


def clean_lashes():
    """soft_lashes without the dark root at the inner corner."""
    return fine_lashes((84, 23), bare=True, thick=1.25)


FRAME = [(1, .01, .70, 13, 50), (-1, .01, .78, 15, 45), (1, .03, .84, 8, 54), (-1, .03, .90, 9, 47), (1, .02, .80, 5, 54), (1, .05, .92, 0, 58), (1, .08, .95, 0, 61), (1, .11, .84, 0, 63), (1, .14, .88, 0, 65), (-1, .02, .85, 3, 48), (-1, .045, .95, 1, 44), (-1, .07, .97, 0, 50), (-1, .095, .90, 0, 54), (-1, .12, .92, 0, 58), (-1, .145, .88, 0, 61)]
HAIRLINE = [(0, 37.5), (22, 37), (38, 32.5), (50, 22), (59, 9), (67, -4), (75, -12), (83, -6), (91, 3), (100, 5), (112, -5), (124, -18), (140, -28), (180, -34)]
SAIGE = dict(
    macro=dict(gender=0, age=.535, muscle=.62, weight=.48, height=.68, proportions=.95, form_a=.96, form_b=.95, race={"caucasian": 1.0}),
    detail={"head-oval": .6, "forehead-temple-decr": .3, "head-scale-vert-incr": .1, "chin-width-decr": .75, "chin-triangle": .15, "eye-corner2-up": .8, "eye-trans-in": .3, "eye-height2-incr": .6, "eye-height1-incr": .3, "eye-height3-incr": .4, "cheek-bones-incr": .5, "cheek-trans-up": .35, "cheek-volume-incr": .15,
            "nose-width1-decr": .4, "nose-width2-decr": .45, "nose-scale-horiz-decr": .3, "nose-nostrils-width-decr": .7, "nose-flaring-decr": .4, "nose-point-width-decr": .5, "nose-width3-decr": .35, "nose-point-up": .25, "nose-volume-decr": .35,
            "mouth-upperlip-volume-incr": .5, "mouth-lowerlip-volume-incr": .5, "mouth-scale-horiz-incr": .35, "mouth-cupidsbow-incr": .4, "mouth-upperlip-height-incr": .35, "mouth-lowerlip-height-incr": .25, "mouth-angles-up": .35,
            "neck-scale-horiz-decr": .8, "neck-scale-depth-decr": .45, "measure-shoulder-dist-decr": .15, "upperarm-shoulder-muscle-decr": .2, "ear-scale-decr": .3, "ear-wing-decr": .6,
            "form-1": .5, "form-2": .2, "measure-upperleg-height-incr": .35, "measure-lowerleg-height-incr": .3, "form-3": .5, "form-4": .1},
    fit=dict(hold=.6, back=.012, pit=.22, arm=.042, hide=.004, main=dict(short_col="f0ece3"), crop=dict(short_col="e2356c"), club=dict(short_col="175f67", arm=.044), ease=.014, short=.046, follow=.65, flare=.014, rows=17),
    style=dict(head=1.08, eye=1.40, hand=1.03, foot=1.02, eye_open=0),
    mood={"mouthSmileLeft": .42, "mouthSmileRight": .42, "cheekSquintLeft": .2, "cheekSquintRight": .2, "mouthShrugLower": .22, "mouthLowerDownLeft": -.3, "mouthLowerDownRight": -.3, "mouthUpperUpLeft": -.2, "mouthUpperUpRight": -.2, "browInnerUp": .22, "eyeBlinkLeft": .12, "eyeBlinkRight": .12, "eyeSquintLeft": .08, "eyeSquintRight": .08},
    shape=[
        ("scale", "spine-4", (0, .075, 0), (.40, .085, .40), (.89, 1, .94)),
        ("move", "l-upper-leg", (.070, .010, .02), (.075, .125, .12), (.017, 0, 0)),
        ("move", "l-upper-leg", (-.005, .020, -.095), (.085, .085, .075), (.004, .016, -.036)),
        ("move", "l-upper-leg", (-.005, -.090, -.080), (.080, .045, .060), (0, .008, .010)),
        ("move", "l-shoulder", (-.085, -.105, .09), (.075, .065, .08), (0, .012, .014)),
        ("scale", "l-upper-leg", (.010, -.200, 0), (.09, .13, .12), (.955, 1, .97)),
        ("scale", "l-knee", (0, .02, 0), (.09, .11, .10), (.93, 1, .95)), ("scale", "l-ankle", (0, .06, 0), (.07, .10, .08), (.90, 1, .92)), ("move", "l-knee", (.004, -.13, -.05), (.05, .08, .05), (.003, 0, -.007)),
    ],
    sculpt=[
        ("move", (0, -1.72, .35), (.45, .30, .5), (0, .05, .03)),       # chin a little shorter and further forward
        ("scale", (0, -1.62, .35), (.75, .42, .8), (.68, 1, 1)),       # a small rounded chin
        ("scale", (0, .9, 0), (1.6, .7, 1.4), (.93, 1, 1)),           # narrower temples
        ("move", (.95, -1.15, -.1), (.35, .45, .6), (-.05, .02, 0)),   # softer corner of the jaw
        ("scale", (0, -1.15, .1), (1.3, .65, 1.0), (.91, 1, 1)),      # a slimmer lower face
        ("scale", (0, -2.3, -.6), (1.3, .7, 1.3), (.88, 1, .93)),      # a slim neck
        ("scale", (0, -.40, -.2), (1.7, .75, 1.3), (.918, 1, 1)),      # narrower at the ears and cheeks
        ("move", (.76, .0, .1), (.13, .10, .35), (0, .024, 0)),        # outer corner of the eye
        ("move", (.36, -1.12, .4), (.10, .09, .3), (0, .022, 0)),      # corner of the mouth
        ("move", (0, .28, .5), (.35, .3, .4), (0, 0, -.03)),           # softer brow bone
        ("move", (.70, -.34, .35), (.33, .25, .4), (.008, .03, .042)),  # apples of the cheeks
        ("move", (.50, .20, .25), (.28, .14, .4), (0, .035, .065)),     # lids less deep under the brow
        ("move", (0, .1, .5), (.13, .35, .3), (0, 0, .03)),            # root of the nose
    ],
    look=dict(tone="c08c71", light="d0a28a", warm="ad6c50", blush="c3625a", blush_k=.30, nose_k=.14, lip="a3454f", lip_k=.80, ao=.3, soft=26, teeth_shade=.80, firm_teeth=True, teeth_line=1.0, teeth_slim=.80, gum=.16, teeth_dark=12, arch=60, teeth_n=41, teeth_arc=.021, tooth="ece4d6", teeth_back=.002, scallop=.0011, teeth_lip=.45, mouth_in=(.001, 24), lip_soft=3.2, lip_sheen=.05, liner_k=.85, liner=.0024, lid_in=1.09, lid_dark=1.0, lid_col="a5644f", fine=19700, liner_col="2b1a14", shadow="96604c", shadow_k=.26,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.25, iris=.60, pupil=.30, ring=.74, iris_top=.25, lid_shade=.9, white_shade=.8, glint=((-.30, .26, .16, 1),), eye_rough=.2, liner_up=3.4, eye=("081a22", "265564", "78a9b2"),
              moods=dict(
                  smile=dict(both(mouthSmile=1.05, mouthStretch=.3, mouthUpperUp=1.0, mouthLowerDown=.95, cheekSquint=.9, eyeSquint=.32, browOuterUp=.2), jawOpen=.12, mouthRollUpper=.25, browInnerUp=.2),
                  laugh=dict(both(mouthSmile=1.05, mouthStretch=.45, mouthUpperUp=1.1, mouthLowerDown=.6, cheekSquint=1.1, eyeSquint=.55, browOuterUp=.3), jawOpen=.5, mouthRollUpper=.2, browInnerUp=.35),
                  sad={"browInnerUp": 1.7, "mouthFrownLeft": .5, "mouthFrownRight": .5, "mouthShrugLower": .35, "eyeSquintLeft": .15, "eyeSquintRight": .15},
                  frown={"mouthFrownLeft": .6, "mouthFrownRight": .6, "browDownLeft": .35, "browDownRight": .35, "mouthShrugLower": .35}),
              brow=dict(pts=[(.21, .322, .018), (.31, .340, .046), (.48, .372, .053), (.68, .398, .042), (.93, .300, .011)], col="59401f", n=1400, hair=4.2, core=.40, soft=330, lift=.0012), lash_draw=fine_lashes, lash=.80, lash_low=.09, lash_col="1a100c",
              scalp="b08650", scalp_k=.75, scalp_soft=8, hairline=HAIRLINE),
    hair=dict(col=("94754b", "c5a169", "eedcb4"), root=.0, tip=.22, rough=.60, seed=4, round=.72, dense=.83, shade=.28, fringe=3900, uneven=1.0, cap_k=1.0, root_lift=.0085, cap_lift=.011, clear=.019, back=.55, loose=.14, wave_top=.0, pole=(180, 58), wave=1.9, freq=41, body=2.0, crown=.15, stand=.35, low_front=.25, front_k=1.35, baby=46, frame_w=.052, frame_in=1.0, mid_w=.062, frame=FRAME, frame_lift=.015, frame_wave=1.0, frame_out=1.15, ends=(131, 145, 180), fly=0, part=13, long=.25,
              line=HAIRLINE),
)

# The same head on the newer body: proportions and necklines adjusted.
SAIGE_3 = dict(SAIGE,
    fit=dict(SAIGE["fit"], follow=.62, main=dict(short_col="f0ece3", neck=("deep", .222), half=.080), crop=dict(short_col="e2356c", neck=("deep", .195), half=.082), club=dict(short_col="175f67", arm=.044, neck=("open", .165), half=.072)),
    shape=[
        ("scale", "spine-4", (0, .075, 0), (.40, .085, .40), (.89, 1, .94)),
        ("move", "l-upper-leg", (.070, .000, .02), (.075, .125, .12), (.010, 0, 0)),
        ("move", "l-upper-leg", (-.005, .020, -.095), (.085, .085, .075), (.002, .004, .015)),
        ("move", "l-upper-leg", (-.005, -.090, -.080), (.080, .045, .060), (0, .006, .001)),
        ("move", "l-shoulder", (-.085, -.105, .09), (.075, .065, .08), (-.006, .012, .014)),
        ("scale", "l-upper-leg", (.010, -.190, 0), (.10, .18, .13), (1.15, 1, 1.14)),
        ("scale", "l-knee", (0, .02, 0), (.09, .08, .10), (1.03, 1, 1.02)),
        ("scale", "l-knee", (.004, -.135, -.015), (.08, .11, .09), (1.23, 1, 1.20)), ("move", "l-knee", (.004, -.12, -.05), (.05, .08, .05), (.003, 0, -.007)),
        ("scale", "l-ankle", (0, .05, 0), (.07, .07, .08), (.98, 1, .99)),
    ])

# The same again: her shorts lie closer below the skirt, so they never come through it.
SAIGE_4 = dict(SAIGE_3, fit=dict(SAIGE_3["fit"], lining=-.003))

# The same Saige with a finer face, softer light and combed, finer hair.
HAIRLINE_7 = [(0, 35.5), (13, 36.2), (24, 33.2), (36, 26), (47, 15.5), (56, 4.5), (65, -6), (74, -12), (83, -6), (91, 3), (100, 5), (112, -5), (124, -18), (140, -28), (180, -34)]
SAIGE_7 = dict(SAIGE_4,
    detail=dict(SAIGE_4["detail"], **{"eye-trans-in": .9, "nose-nostrils-width-decr": .6, "nose-flaring-decr": .3, "nose-width3-decr": .5}),
    style=dict(SAIGE_4["style"], eye=1.46), keep_eyes=True,
    mood=dict(both(mouthSmile=.46, cheekSquint=.50, eyeBlink=.10, eyeSquint=.20, browOuterUp=.08), mouthShrugLower=.10, browInnerUp=0),
    sculpt=[
        # skull and ears
        ("scale", (0, .95, -1.5), (2.6, .85, 1.6), (.82, 1, .97)), ("scale", (0, .95, -1.2), (2.4, .9, 1.6), (1, .82, 1)),
        ("move", (0, .5, -2.9), (1.7, 1.1, .9), (0, -.03, .22)), ("move", (1.392, -0.482, -1.285), (0.321, 0.642, 0.642), (-0.115, 0.215, 0)), ("move", (1.28, -.58, -1.15), (.34, .40, .60), (-.17, .06, -.06)), ("move", (1.15, -.60, -1.15), (.30, .34, .60), (-.17, .10, -.10)),
        # brow, lids, almond eyes
        ("move", (.50, .20, .25), (.34, .13, .4), (0, 0, .070)), ("move", (0, .28, .5), (.40, .3, .4), (0, 0, -.02)),
        ("move", (.50, .38, .40), (.40, .16, .4), (0, 0, -.025)), ("soft", (.50, .28, .3), (.34, .07, .4), 2), ("move", (.75, -.01, .1), (.14, .10, .35), (.02, .042, 0)), ("move", (.25, -.02, .40), (.17, .17, .4), (0, -.085, 0)),
        # a high round cheekbone, below it the cheek falls in and runs to a small chin
        ("move", (0.792, -0.353, 0.214), (0.364, 0.214, 0.482), (0, 0.021, 0.085)), ("move", (0.707, -0.985, 0.107), (0.257, 0.321, 0.535), (0, 0, 0.009)), ("move", (0.664, -1.338, 0), (0.364, 0.278, 0.535), (0, 0, -0.016)),
        ("width", [(-1.63, .595), (-1.50, .702), (-1.34, .818), (-1.07, .985), (-.75, 1.125), (-.49, 1.165), (-.20, 1.18)], 0, 0), ("soft", (0.707, -0.857, 0.214), (0.364, 0.45, 0.642), 14),
        ("move", (0, -1.735, 0.428), (0.45, 0.278, 0.535), (0, 0.185, 0.040)), ("scale", (0, -1.66, 0.375), (0.428, 0.236, 0.535), (.95, 1, 1.05)),
        # a short nose with a full round tip and clear wings
        ("move", (0, -0.664, 0.642), (0.45, 0.214, 0.535), (0, 0.022, 0)), ("move", (.33, .10, .45), (.12, .30, .3), (0, 0, .02)), ("move", (.27, .12, .45), (.14, .18, .3), (0, 0, .024)), ("move", (.205, -.02, .42), (.085, .14, .3), (0, 0, .018)), ("move", (.17, -.10, .45), (.08, .10, .3), (0, 0, .018)), ("move", (.19, .05, .45), (.07, .14, .3), (0, 0, .0)), ("move", (.205, -.115, .45), (.055, .08, .3), (0, 0, .018)), ("soft", (.34, .05, .45), (.14, .26, .35), 5),
        ("move", (0, -.14, .5), (.16, .26, .35), (0, 0, .026)), ("move", (0, -0.364, 0.642), (0.107, 0.15, 0.375), (0, 0, 0.021)), ("move", (0.246, -0.6, 0.589), (0.107, 0.096, 0.214), (0.021, -0.006, 0.025)), ("move", (0.385, -0.578, 0.45), (0.075, 0.139, 0.214), (0, 0, -0.041)),
        # full lips, not wide, a marked bow, corners level
        ("scale", (0, -1.049, 0.589), (0.803, 0.364, 0.535), (.97, .97, 1)), ("move", (0, -1.055, 0.664), (0.364, 0.161, 0.321), (0, 0, 0.028)), ("move", (0.091, -0.889, 0.707), (0.054, 0.054, 0.214), (0, 0.011, 0.011)), ("move", (0, -0.894, 0.707), (0.037, 0.054, 0.214), (0, -0.013, -0.005)),
        ("soft", (0, -0.803, 0.696), (0.15, 0.075, 0.268), 5), ("move", (0, -1.36, 0.535), (0.278, 0.075, 0.321), (0, 0, -0.064)), ("move", (0.385, -1.049, 0.482), (0.086, 0.075, 0.268), (0, 0.028, -0.021)), ("move", (0.471, -1.049, 0.428), (0.182, 0.214, 0.375), (0, 0, -0.07)), ("move", (0, -1.039, 0.664), (0.257, 0.203, 0.321), (0, 0, 0.013)), ("move", (0.642, -1.413, 0), (0.321, 0.3, 0.535), (0, 0.011, -0.123)), ("move", (0.321, -1.735, -0.161), (0.364, 0.236, 0.385), (0, 0.064, -0.032)), ("move", (0, -1.992, -0.482), (0.642, 0.257, 0.428), (0, 0.075, 0)),
        # slender neck
        ("scale", (0, -2.5, -1.5), (1.4, .8, 1.4), (.86, 1, .90)),
        # round soft chin, a finer jaw under the hair, a soft tip of the nose, clear outer corners of the eyes
        ("move", (0, -1.049, 0.642), (0.589, 0.278, 0.75), (0, -0.059, 0)), ("move", (0, -1.981, 0.321), (0.857, 0.385, 0.964), (0, 0.095, 0.021)),
        ("skin", (0, -1.713, 0.321), (0.535, 0.321, 0.535), 6), ("taper", ((-2.0, .01), (-1.7, .035), (-1.5, .064), (-1.3, .068), (-1.1, .052), (-.9, .03), (-.6, 0)), 0, 0), ("skin", (0.75, -1.231, -0.107), (0.364, 0.364, 0.642), 8),
        ("skin", (0.161, -0.771, 0.642), (0.107, 0.086, 0.214), 8), ("skin", (0.122, -0.642, 0.664), (0.096, 0.075, 0.268), 2), ("skin", (0, -0.6, 0.75), (0.257, 0.139, 0.321), 1), ("skin", (.13, -.12, .50), (.17, .30, .3), 14), ("skin", (0, -.34, .75), (.17, .30, .35), 5), ("move", (0, -0.59, 0.85), (0.19, 0.20, 0.30), (0, 0.004, 0.014)), ("skin", (0, -0.514, 0.921), (0.161, 0.139, 0.257), 5), ("scale", (0, -.30, .72), (.24, .42, .45), (1.03, 1, 1)), ("scale", (0, -.55, .85), (.26, .17, .35), (.98, 1.0, 1)), ("soft", (0, -.20, .80), (.22, .44, .45), 7), ("skin", (.80, .03, .20), (.07, .07, .25), 5), ("skin", (.175, .02, .50), (.11, .20, .3), 12), ("skin", (.160, -.07, .46), (.075, .09, .25), 8), ("skin", (0.535, -0.321, 0.428), (0.385, 0.15, 0.321), 6),
        ("move", (.165, .02, .55), (.095, .26, .3), (0, 0, -.026)), ("move", (.215, -.06, .45), (.07, .12, .3), (0, 0, -.022)), ("move", (.15, -.25, .6), (.07, .16, .3), (0, 0, -.022)), ("move", (0, -.06, .65), (.075, .30, .3), (0, 0, .014)), ("skin", (.14, -.05, .55), (.14, .26, .3), 2),
        # a shorter, finer tip of the nose and a mouth that lies back a little
        ("move", (0, -.57, .80), (.20, .15, .28), (0, .030, -.024)), ("scale", (0, -.57, .74), (.20, .14, .24), (.92, 1, 1)), ("move", (0, -1.06, .55), (.46, .26, .45), (0, 0, -.034)),
        ("move", (.215, -.62, .58), (.10, .13, .25), (.026, 0, .010)), ("move", (0, -.33, .76), (.11, .19, .30), (0, 0, .018)),
        ("warp", [(0.21, -0.062, 0.35), (0.83, 0.06, 0.285), (0.305, 0.064, 0.454), (0.38, 0.104, 0.476), (0.525, 0.128, 0.478), (0.685, 0.112, 0.435), (0.31, -0.128, 0.389), (0.38, -0.128, 0.406), (0.535, -0.12, 0.424), (0.695, -0.068, 0.37), (0.12, 0.05, 0.53), (0.12, -0.12, 0.495), (0.25, 0.33, 0.613), (0.5, 0.36, 0.574), (0.75, 0.33, 0.476), (0.95, 0.12, 0.21), (0.95, -0.1, 0.177), (0.75, -0.3, 0.368), (0.5, -0.32, 0.425), (0.27, -0.27, 0.438), (0, 0, 0.647), (0, 0.4, 0.599), (0, -0.4, 0.884), (0, 0.75, 0.565), (0.4, 0.72, 0.501), (0.72, 0.5, 0.447), (0, 1, 0.494), (0.45, 0.95, 0.37), (0.8, 0.75, 0.228)],
            [(-0.005, -0.006, 0), (-0.042, -0.034, 0), (-0.012, -0.056, 0), (-0.013, -0.043, 0), (-0.025, -0.057, 0), (-0.035, -0.054, 0), (-0.012, 0.027, 0), (-0.013, -0.007, 0), (-0.024, -0.03, 0), (-0.035, -0.043, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)], 1),
        ("warp", [(0.2, -0.07, 0.347), (0.795, 0.02, 0.285), (0.29, 0.024, 0.463), (0.365, 0.052, 0.479), (0.5, 0.064, 0.478), (0.655, 0.052, 0.43), (0.295, -0.136, 0.394), (0.365, -0.144, 0.407), (0.51, -0.152, 0.417), (0.665, -0.104, 0.359), (0.12, 0.05, 0.541), (0.12, -0.12, 0.488), (0.25, 0.33, 0.616), (0.5, 0.36, 0.575), (0.75, 0.33, 0.47), (0.95, 0.12, 0.204), (0.95, -0.1, 0.168), (0.75, -0.3, 0.358), (0.5, -0.32, 0.421), (0.27, -0.27, 0.448), (0, 0, 0.647), (0, 0.4, 0.599), (0, -0.4, 0.894), (0, 0.75, 0.564), (0.4, 0.72, 0.501), (0.72, 0.5, 0.445), (0, 1, 0.494), (0.45, 0.95, 0.37), (0.8, 0.75, 0.229)],
            [(0.005, 0.002, 0), (-0.007, 0.006, 0), (0.003, -0.016, 0), (0.002, 0.009, 0), (-0, 0.007, 0), (-0.005, 0.006, 0), (0.003, 0.035, 0), (0.002, 0.009, 0), (0.001, 0.002, 0), (-0.005, -0.007, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)], 1),
        ("warp", [(0.2, -0.062, 0.355), (0.79, 0.024, 0.285), (0.29, 0.028, 0.464), (0.365, 0.06, 0.481), (0.5, 0.072, 0.478), (0.65, 0.056, 0.43), (0.295, -0.12, 0.397), (0.365, -0.132, 0.409), (0.51, -0.148, 0.419), (0.66, -0.104, 0.359), (0.12, 0.05, 0.547), (0.12, -0.12, 0.498), (0.25, 0.33, 0.616), (0.5, 0.36, 0.575), (0.75, 0.33, 0.469), (0.95, 0.12, 0.201), (0.95, -0.1, 0.168), (0.75, -0.3, 0.357), (0.5, -0.32, 0.423), (0.27, -0.27, 0.467), (0, 0, 0.647), (0, 0.4, 0.599), (0, -0.4, 0.893), (0, 0.75, 0.564), (0.4, 0.72, 0.501), (0.72, 0.5, 0.445), (0, 1, 0.494), (0.45, 0.95, 0.37), (0.8, 0.75, 0.229)],
            [(0.005, -0.006, 0), (-0.002, 0.002, 0), (0.003, -0.02, 0), (0.002, 0.001, 0), (-0, -0.001, 0), (-0, 0.002, 0), (0.003, 0.019, 0), (0.002, -0.003, 0), (0.001, -0.002, 0), (-0, -0.007, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)], 1),
    ],
    look=dict(fair=True, tone="c99a76", light="dfb793", warm="bb8866", blush="ea8a84", blush_k=.32, blush_at=(.74, -.42, .33, .22), relief=.75, edge=.20, glow="e0b792", brow_glow=.35, nose_k=.19, satin=(.53, .37, .50, .16), lip="bb5a58", lip_up="b85e5c", lip_rim="b0705f", lip_rose="c07a72", lip_bow=.20, gloss_wide=15, planes=1.25, contour=("b98468", .50, 1.45), planes_light="e3bd98", nostril=.10, nostril_in=.28, nostril_ao=(.86, .50), nostril_at=(.140, -.652, .046, .028, .42), teeth_tip=("e2c8bc", .25), warm_tip=.12, nose_under=("c98a74", .35), lip_k=1.0, lip_shine=.34, lip_corner=("a06a52", .503, -1.023, .059, .064, .16), lip_soft=4.2, lip_inside=("6a2420", .92, 11, 18, .10, .32), lip_deep=("5a2422", .25, .60, .80, .74, .34), wing_warm=("dd9a78", .45), mottle=.20,
              lash_fwd=.45, lower_liner=(.55, .0065, "6b4636"), eye_rose=(1.0, .985, .99), smoky=("9a644a", .42), liner_k=.88, liner=.0026, liner_up=1.7, liner_end=.678, liner_col="2c1b14", shadow="85523a", shadow_k=.50, corner_bare=(.27, .40), lid_in=.93, lid_col="d89a80", lid_warm=.0, lid_light=.55, tip_shine=.40, corner_matte=.4, edge_matte=.35, rim_seen=True, inner_light=("dcb091", .45), inner_col="b07260", mouth_col="4a1a18", tongue_low=.0020, tongue="cc6f6a", tongue_shade=("4a1a17", .72, .95, .02, .20), tongue_line=.05, lid_satin=("c99a86", .45), fold=(.44, .0078, "84503f"), fold_wide=.22, lids_open=1, soft=26, fine=15300, needles=.06, fine_wrist=True, ao=.2,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.34, tear=("cf8a7a", .211, -.070, .050, .9), white_at=(-.01, .075), white="c3bcb8", white_shade=.80, gaze_in=1.5, iris=.466, pupil=.335, ring=.84, white_side=(.50, "b8988c"), iris_top=.60, lid_shade=1.05, glint=((-.24, .26, .155, 1.0), (.24, -.42, .13, .12)), glint_soft=.45, eye_rough=.14, eye=("203a48", "3f6376", "83a6b0"),
              brow=dict(pts=[(.185, .338, .027), (.34, .376, .049), (.54, .414, .054), (.74, .436, .045), (.99, .326, .013)], col="5e4226", n=3800, hair=1.7, core=.45, soft=420, inner=.07, inner_at=70, lift=.0012),
              teeth_shade=.90, teeth_edge=(2, 3), tongue_soft=12, teeth_warm=(1.0, .76, .68), firm_teeth=True, teeth_line=.78, lateral=.0005, teeth_grey="b8aa98", teeth_wide=1.03, teeth_up=dict(smile=.0005, laugh=.0026), teeth_rest=dict(jaw_open=.0045), teeth_low=dict(laugh=.011, jaw_open=-.006), teeth_in=dict(smile=.0045), teeth_room=.025, teeth_slim=1.0, gum=.02, teeth_dark=10, arch=76, arch_low=56, teeth_n=77, teeth_fine=True, tongue_wide=2.35, tongue_round=.15, teeth_arc=.075, teeth_rise=.031, tooth="e0dbd1", teeth_back=.0065, scallop=.0005, teeth_lip=.26, mouth_in=(.003, 24, .003),
              moods=dict(SAIGE["look"]["moods"],
                  smile=dict(both(eyeBlink=.0, mouthSmile=.12, cheekSquint=.50, eyeSquint=.12, eyeWide=.0, browOuterUp=.26), jawOpen=.10, browInnerUp=.0),
                  laugh=dict(both(mouthSmile=.10, cheekSquint=.58, eyeSquint=.24, eyeBlink=0, eyeWide=.0, browOuterUp=.36), jawOpen=.305, browInnerUp=.02),
                  smirk=dict(both(mouthSmile=.42, cheekSquint=.45, eyeSquint=.14, browOuterUp=.12), mouthSmileLeft=.50, browOuterUpLeft=.30)),
              shape=dict(smile=[("move", (.56, .44, .40), (.40, .24, .6), (0, 0.034, 0)), ("move", (.20, .36, .45), (.18, .22, .6), (0, 0.004, 0)), ("move", (.50, -.14, .43), (.24, .10, .5), (0, .034, .014)), ("move", (.27, -.08, .42), (.10, .07, .3), (0, .018, .002)), ("move", (.44, .07, .46), (.17, .06, .3), (0, .022, .004)), ("move", (.80, .02, .28), (.08, .06, .3), (0, -.018, 0)), ("move", (.67, -.364, .30), (0.23, 0.18, 0.375), (0.004, 0.132, 0.140))],    # the lower lid rises in a bow, the cheek below it
                         laugh=[("move", (.56, .44, .40), (.40, .24, .6), (0, 0.056, 0)), ("move", (.20, .36, .45), (.18, .22, .6), (0, 0.008, 0)), ("move", (.50, -.14, .43), (.24, .10, .5), (0, .046, .014)), ("move", (.27, -.08, .42), (.10, .07, .3), (0, .026, .002)), ("move", (.44, .07, .46), (.17, .06, .3), (0, .022, .004)), ("move", (.80, .02, .28), (.08, .06, .3), (0, -.022, 0)), ("move", (.67, -.364, .30), (0.23, 0.18, 0.375), (0.004, 0.155, 0.155))]),
              apples={m: [("move", (.71, -.34, .22), (.27, .27, .45), (.010 * k, .038 * k, .036 * k)), ("move", (.27, -.32, .50), (.13, .22, .3), (0, 0, -.013 * k)), ("move", (.36, -.66, .42), (.07, .12, .3), (0, 0, -.012 * k))] + ([("move", (.40, -1.44, .15), (.24, .26, .5), (0.014, -0.002, 0.002))] if m == "laugh" else []) for m, k in (("smile", 4.0), ("laugh", 6.89231))},
              mood_lids=dict(smile=[([(0.205, -0.058, 0.382), (0.795, 0.04, 0.314), (0.295, 0.032, 0.464), (0.37, 0.076, 0.484), (0.505, 0.096, 0.486), (0.655, 0.076, 0.443), (0.3, -0.096, 0.394), (0.37, -0.092, 0.423), (0.515, -0.064, 0.48), (0.665, -0.02, 0.46), (0.12, 0.05, 0.555), (0.12, -0.12, 0.523), (0.25, 0.33, 0.616), (0.5, 0.36, 0.572), (0.75, 0.33, 0.464), (0.95, 0.12, 0.197), (0.95, -0.1, 0.313), (0.75, -0.3, 0.515), (0.5, -0.32, 0.55), (0.27, -0.27, 0.521), (0, 0, 0.647), (0, 0.4, 0.6), (0, -0.4, 0.912), (0, 0.75, 0.566), (0.4, 0.72, 0.503), (0.72, 0.5, 0.452), (0, 1, 0.496), (0.45, 0.95, 0.365), (0.8, 0.75, 0.232)], [(-0, -0.004, 0), (-0.008, -0.019, 0), (-0.002, -0.024, 0), (-0.003, -0.015, 0), (-0.005, -0.006, 0), (-0.005, -0.017, 0), (-0.002, 0.018, 0), (-0.003, 0.006, 0), (-0.004, -0.013, 0), (-0.005, -0.021, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]), ([(0.205, -0.058, 0.382), (0.79, 0.026, 0.313), (0.295, 0.02, 0.466), (0.37, 0.064, 0.486), (0.5, 0.084, 0.486), (0.65, 0.056, 0.442), (0.3, -0.084, 0.396), (0.37, -0.084, 0.426), (0.515, -0.068, 0.47), (0.66, -0.036, 0.453), (0.12, 0.05, 0.555), (0.12, -0.12, 0.523), (0.25, 0.33, 0.616), (0.5, 0.36, 0.572), (0.75, 0.33, 0.463), (0.95, 0.12, 0.196), (0.95, -0.1, 0.311), (0.75, -0.3, 0.515), (0.5, -0.32, 0.55), (0.27, -0.27, 0.523), (0, 0, 0.647), (0, 0.4, 0.6), (0, -0.4, 0.913), (0, 0.75, 0.566), (0.4, 0.72, 0.503), (0.72, 0.5, 0.452), (0, 1, 0.496), (0.45, 0.95, 0.365), (0.8, 0.75, 0.232)], [(-0, -0.004, 0), (-0.003, -0.005, 0), (-0.002, -0.012, 0), (-0.003, -0.003, 0), (-0, 0.006, 0), (-0, 0.003, 0), (-0.002, 0.006, 0), (-0.003, -0.002, 0), (-0.004, -0.009, 0), (-0, -0.005, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]), ([(0.205, -0.058, 0.382), (0.785, 0.018, 0.315), (0.295, 0.016, 0.469), (0.365, 0.056, 0.483), (0.5, 0.088, 0.486), (0.65, 0.056, 0.442), (0.3, -0.08, 0.396), (0.365, -0.084, 0.425), (0.51, -0.076, 0.475), (0.66, -0.04, 0.449), (0.12, 0.05, 0.556), (0.12, -0.12, 0.523), (0.25, 0.33, 0.616), (0.5, 0.36, 0.572), (0.75, 0.33, 0.463), (0.95, 0.12, 0.196), (0.95, -0.1, 0.31), (0.75, -0.3, 0.515), (0.5, -0.32, 0.55), (0.27, -0.27, 0.524), (0, 0, 0.647), (0, 0.4, 0.6), (0, -0.4, 0.913), (0, 0.75, 0.566), (0.4, 0.72, 0.503), (0.72, 0.5, 0.452), (0, 1, 0.496), (0.45, 0.95, 0.365), (0.8, 0.75, 0.232)], [(-0, -0.004, 0), (0.002, 0.003, 0), (-0.002, -0.008, 0), (0.002, 0.005, 0), (-0, 0.002, 0), (-0, 0.003, 0), (-0.002, 0.002, 0), (0.002, -0.002, 0), (0.001, -0.001, 0), (-0, -0.001, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)])], laugh=[([(0.205, -0.056, 0.385), (0.8, 0.05, 0.322), (0.295, 0.036, 0.465), (0.37, 0.08, 0.485), (0.505, 0.1, 0.488), (0.66, 0.08, 0.444), (0.3, -0.088, 0.39), (0.37, -0.08, 0.423), (0.52, -0.04, 0.479), (0.67, 0.004, 0.469), (0.12, 0.05, 0.555), (0.12, -0.12, 0.524), (0.25, 0.33, 0.615), (0.5, 0.36, 0.568), (0.75, 0.33, 0.462), (0.95, 0.12, 0.195), (0.95, -0.1, 0.358), (0.75, -0.3, 0.527), (0.5, -0.32, 0.556), (0.27, -0.27, 0.512), (0, 0, 0.647), (0, 0.4, 0.601), (0, -0.4, 0.912), (0, 0.75, 0.567), (0.4, 0.72, 0.504), (0.72, 0.5, 0.457), (0, 1, 0.496), (0.45, 0.95, 0.366), (0.8, 0.75, 0.233)], [(-0, -0.002, 0), (-0.013, -0.032, 0), (-0.002, -0.03, 0), (-0.003, -0.024, 0), (-0.005, -0.014, 0), (-0.01, -0.027, 0), (-0.002, 0.018, 0), (-0.003, 0.0058, 0), (-0.009, -0.024, 0), (-0.01, -0.0314, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]), ([(0.205, -0.052, 0.385), (0.785, 0.02, 0.326), (0.295, 0.024, 0.47), (0.365, 0.056, 0.484), (0.5, 0.08, 0.487), (0.65, 0.052, 0.444), (0.3, -0.076, 0.393), (0.365, -0.072, 0.424), (0.51, -0.056, 0.479), (0.66, -0.024, 0.47), (0.12, 0.05, 0.555), (0.12, -0.12, 0.524), (0.25, 0.33, 0.615), (0.5, 0.36, 0.568), (0.75, 0.33, 0.46), (0.95, 0.12, 0.195), (0.95, -0.1, 0.356), (0.75, -0.3, 0.526), (0.5, -0.32, 0.556), (0.27, -0.27, 0.515), (0, 0, 0.647), (0, 0.4, 0.601), (0, -0.4, 0.912), (0, 0.75, 0.567), (0.4, 0.72, 0.504), (0.72, 0.5, 0.457), (0, 1, 0.496), (0.45, 0.95, 0.366), (0.8, 0.75, 0.234)], [(-0, -0.006, 0), (0.002, -0.002, 0), (-0.002, -0.018, 0), (0.002, -0, 0), (-0, 0.006, 0), (-0, 0.001, 0), (-0.002, 0.006, 0), (0.002, -0.0022, 0), (0.001, -0.008, 0), (-0, -0.0034, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]), ([(0.205, -0.054, 0.384), (0.79, 0.022, 0.322), (0.295, 0.016, 0.471), (0.37, 0.056, 0.488), (0.5, 0.08, 0.487), (0.65, 0.052, 0.444), (0.3, -0.072, 0.393), (0.37, -0.068, 0.422), (0.515, -0.06, 0.479), (0.66, -0.028, 0.471), (0.12, 0.05, 0.556), (0.12, -0.12, 0.524), (0.25, 0.33, 0.615), (0.5, 0.36, 0.568), (0.75, 0.33, 0.46), (0.95, 0.12, 0.195), (0.95, -0.1, 0.356), (0.75, -0.3, 0.526), (0.5, -0.32, 0.556), (0.27, -0.27, 0.516), (0, 0, 0.647), (0, 0.4, 0.601), (0, -0.4, 0.912), (0, 0.75, 0.567), (0.4, 0.72, 0.504), (0.72, 0.5, 0.457), (0, 1, 0.496), (0.45, 0.95, 0.366), (0.8, 0.75, 0.234)], [(-0, -0.004, 0), (-0.003, -0.004, 0), (-0.002, -0.01, 0), (-0.003, -0, 0), (-0, 0.006, 0), (-0, 0.001, 0), (-0.002, 0.002, 0), (-0.003, -0.0062, 0), (-0.004, -0.004, 0), (-0, 0.0006, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)])]),
              lips=dict(
                  rest=dict(top=[(0.000, -0.992, 0.006), (0.115, -0.962, 0.006), (0.233, -0.985, 0.006), (0.336, -1.010, 0.004), (0.413, -1.024, 0.002), (0.459, -1.027, 0.000)], up=[(0.000, -1.160, 0.000), (0.115, -1.150, 0.000), (0.233, -1.133, 0.000), (0.336, -1.096, 0.000), (0.413, -1.058, 0.000), (0.459, -1.031, 0.000)],
                             down=[(0.000, -1.154, 0.000), (0.115, -1.144, 0.000), (0.233, -1.123, 0.000), (0.336, -1.081, 0.000), (0.413, -1.043, 0.000), (0.459, -1.027, 0.000)], low=[(0.000, -1.316, 0.000), (0.115, -1.305, 0.000), (0.233, -1.254, 0.000), (0.336, -1.158, 0.000), (0.413, -1.077, 0.000), (0.459, -1.032, 0.000)], even=30, corner=(.05, .06, 5)),
                  smile=dict(top=[(0.000, -0.922, -0.002), (0.132, -0.902, -0.005), (0.280, -0.908, -0.029), (0.404, -0.909, -0.078), (0.496, -0.899, -0.145), (0.555, -0.889, -0.185)], up=[(0.000, -1.046, -0.012), (0.147, -1.038, -0.015), (0.290, -1.011, -0.035), (0.408, -0.964, -0.081), (0.499, -0.917, -0.147), (0.555, -0.892, -0.185)],
                             down=[(0.000, -1.166, -0.050), (0.147, -1.157, -0.054), (0.290, -1.115, -0.084), (0.408, -1.035, -0.135), (0.499, -0.955, -0.175), (0.555, -0.895, -0.185)], low=[(0.000, -1.290, -0.040), (0.147, -1.279, -0.043), (0.290, -1.226, -0.075), (0.408, -1.122, -0.120), (0.499, -0.998, -0.168), (0.555, -0.901, -0.185)], fold=(.006, -.006, -.010), smile_line=(.092, .230, .085), line_soft=(6, .16), inner_soft=(14, .075), cheek=(.185, .38, .38), calm_out=25, crease=(0.008, 0.016, 0.004), chin=(0, 0, 0), nose=.12, even=40, corner=(.05, .07, 4), calm=12, round=.16),
                  laugh=dict(top=[(0.000, -0.921, -0.002), (0.132, -0.901, -0.003), (0.279, -0.907, -0.020), (0.403, -0.908, -0.059), (0.494, -0.898, -0.117), (0.553, -0.888, -0.150)], up=[(0.000, -1.040, -0.012), (0.146, -1.032, -0.013), (0.289, -1.006, -0.025), (0.407, -0.961, -0.062), (0.497, -0.915, -0.119), (0.553, -0.891, -0.150)],
                             down=[(0.000, -1.310, -0.050), (0.146, -1.281, -0.052), (0.289, -1.202, -0.074), (0.407, -1.086, -0.116), (0.497, -0.975, -0.147), (0.553, -0.895, -0.150)], low=[(0.000, -1.423, -0.040), (0.146, -1.388, -0.041), (0.289, -1.294, -0.065), (0.407, -1.156, -0.101), (0.497, -1.010, -0.140), (0.553, -0.902, -0.150)], fold=(.006, -.006, -.010), smile_line=(.098, .230, .085), line_soft=(7, .17), inner_soft=(16, .075), cheek=(.215, .42, .40), calm_out=25, crease=(0.008, 0.016, 0.004), chin=(0, -0.038, 0), nose=.12, even=40, corner=(.05, .07, 4), calm=12, round=.15)),
              keep_rest=True, blink_fit=([(.22, 1.05), (.29, .942), (.36, .834), (.43, .854), (.50, .875), (.57, .827), (.64, .753), (.71, .514), (.76, .494)], [(.2, 0), (.35, .008), (.5, .035), (.57, .060), (.64, .070), (.72, .050), (.8, .02)]), lash_fore=(.0010, .0018), lash_down=(.9, .35),
              lash_line=(.0024, .95), lash_up=.02, lash_draw=clean_lashes, lash=.56, lash_low=.24, lash_side=.45, lash_out=.30, lash_col="2a1a12",
              hair_shadow=("c9a48c", .05, 3.5, 13), scalp="d2ab7e", scalp_k=.22, scalp_soft=22, hairline=[(a, e - 4.5) for a, e in HAIRLINE_7]),
    mane="silk_waves", chain_even=True,
    hair=dict(line=HAIRLINE_7, part=13, long=.25, tones=("7c6040", "a98a62", "cbb088", "e2cfb0", "f1e6d0"), roots="735738", crown_up=.014, root_lift=.005, root_gap=.42, locks=0, wisps=4, falls=34, edge_ray=True, edge_out=12, front_locks=[], fall_deep=.0088, fall_each=8, fall_draw=.007, wisp_w=(.0022, .0040), end_fine=2.2, ragged=.85, wisp_near=(-11, -5), cap_mix=.35, cap_lift=.0004, root=.74, root_to=.11, tip=.12, sheen=.30, streak=1.4, rows=52, double=False, seed=4, rough=.45, round=.55, wave=2.1, freq=35, body=.024, fall_body=.30, fall_clear=.024, over_amp=.65, edge_to=50, edge_az=(50, 48.5, 47, 45.5), side_ph=(1.5, 4.3), near=6, fall_ear=44, fall_long=(.80, .93), fall=((41, 88), (38, 86)), fall_k=2.6, deep=.0032, col=("6f5136", "b08a5c", "e2c594"),
              part_rise=(2.6, 1.2, 9), fringe=11000, fringe_w=.62, fringe_col=("a2815a", "c0a076", "d6ba92"), fringe_y=(.06, .40, .75), fringe_len=(.45, 1.0), fringe_up=.6, strip_low=-8, loose=.09, uneven=.7, tuft=0, part_even=1, fringe_lean=1.2, fringe_sweep=(.075, .55), fall_smooth=4.2, fall_to=(95, .25), flow=2.4, low_lift=.0045, fall_taper=.36, fall_taper_in=.08, fall_amp=1.5, fall_calm=.25, rise=.36, fall_tips=(4.3, .66), over_low=(.27, .195), fall_edge=(.0080, .88), turned=1.3, chest=(1, 1), clear=.022, ends=(114, 139, 180), strip=.0010, strip_at=.0018, part_u=.56),
)
# end of SAIGE_7

BASE = people.CRAPPY
CRAPPY = dict(BASE,
    mood=dict(BASE["mood"], eyeBlinkLeft=.07, eyeBlinkRight=.14),
    look=dict(BASE["look"], scalp="1c120c", scalp_k=.88, scalp_soft=6, stubble=.50, stubble_col="2a201a", stubble_nose=(-.98, .42), lash_col="17100c",
              brow=dict(pts=[(.15, .23, .066), (.42, .32, .084), (.68, .32, .068), (.94, .18, .024)], col="1f140d", n=760, hair=9, lift=.004)),
    hair=dict(col=("0e0806", "20150f", "423022"), root=.0, tip=.12, rough=.68, seed=9, round=.45, dense=1.5, card=.80, tuft=26, narrow=.25, cap_lift=.0014, strip=.0036, side_up=.0016, top_up=.0065, front_up=.0015, mess=.13, cross=.14, shade=.22, fringe=2600, uneven=1.0, part_u=.5, line=hair.HAIRLINE_M, top=.034, sides=.011, sweep=.05, back_l=.013, tiles=14, stray=300, vary=.40, contrast=1.5),
)
