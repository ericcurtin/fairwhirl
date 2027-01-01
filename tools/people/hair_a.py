# SPDX-License-Identifier: Apache-2.0
"""Long hair in many thin layered cards of drawn strands. Every card grows from the scalp, is swept along by a flow,
falls by its own weight and is kept off the head, the face and the shoulders."""
import numpy as np
from scipy import ndimage as nd
from scipy.interpolate import CubicSpline, PchipInterpolator
from PIL import Image, ImageDraw
import geo
from hair import HAIRLINE_F, HAIRLINE_M, Hair, angles, chain, direction, line, slerp
from paint import *
from skin import Part

SLOTS = 8    # card pictures side by side: 0-2 thick, 3-5 loose, 6-7 a few strands


def tufts(look, k, r, strand, u0, W, S):
    """Short hair for one card: a few thin tufts, each of strands that meet in a point."""
    m = (7, 6, 5, 6, 5, 4, 3, 3)[k]; c = (np.arange(m) + r.uniform(.25, .75, m)) / m; lean = r.normal(0, .07)
    for j in r.permutation(m):
        end = r.uniform(.62, .97); half = .5 / m * r.uniform(.8, 1.35); tip = np.clip(c[j] + lean + r.normal(0, .05), .04, .96); tone = r.normal(0, .7); high = r.uniform(0, 2)
        for i in range(look.get("tuft", 26)):
            x = r.uniform(-1, 1); a = np.clip(c[j] + x * half * 1.25, .01, .99); b = tip + x * half * .16; e = end * (1 - .22 * abs(x) * r.random())
            strand(u0 + .001, u0 + W - .001, u0 + W * a, S / 2048 * r.uniform(4, 8), 0, e, (W * (b - a), W * r.normal(0, .008), r.uniform(2, 5), r.random() * 6), tone + r.normal(0, .6), high + r.random())
    for i in range(5): x = r.uniform(.08, .92); strand(u0 + .001, u0 + W - .001, u0 + W * x, S / 2048 * 3, .1, r.uniform(.7, 1), (W * r.normal(0, .06), W * .01, 4, r.random() * 6), r.normal(0, 1), 3)


def strands_picture(look, size=2048):
    """Colour, cut-out and normals. The left quarter is closed hair for the cap, then the card pictures. Roots at the top."""
    S = size; r = np.random.default_rng(look.get("seed", 1)); lo, mid, hi = (rgb(c) for c in look["col"]); cap = S // 4; cw = (S - cap) // SLOTS
    H = Image.new("F", (S, S), 0.0); A = Image.new("L", (S, S), 0); T = Image.new("F", (S, S), 0.0); dh, da, dt = ImageDraw.Draw(H), ImageDraw.Draw(A), ImageDraw.Draw(T)
    y = np.linspace(0, 1, 40)

    def strand(x0, x1, x, w, y0, y1, drift, tone, lift):
        t = np.linspace(0, 1, 40); yy = y0 + (y1 - y0) * t
        xx = x + drift[0] * t + drift[1] * np.sin(t * drift[2] + drift[3]); xx = np.clip(xx, x0 + w / S, x1 - w / S)
        ww = np.maximum(w * smooth(-.02, .06, t) * (1 - .75 * smooth(.6, 1.0, t)), .9)
        for i in range(39):
            p = [(xx[i] * S - ww[i] / 2, yy[i] * S), (xx[i] * S + ww[i] / 2, yy[i] * S), (xx[i + 1] * S + ww[i + 1] / 2, yy[i + 1] * S + 1), (xx[i + 1] * S - ww[i + 1] / 2, yy[i + 1] * S + 1)]
            dh.polygon(p, fill=float(lift)); dt.polygon(p, fill=float(tone))
            da.polygon(p, fill=255)
            if ww[i] > 3: dh.polygon([(p[0][0] + ww[i] * .3, p[0][1]), (p[1][0] - ww[i] * .3, p[1][1]), (p[2][0] - ww[i + 1] * .3, p[2][1]), (p[3][0] + ww[i + 1] * .3, p[3][1])], fill=float(lift + .5))
    for _ in range(900):    # the cap
        strand(0, cap / S, r.random() * cap / S, r.uniform(2, 7), -.02, 1.02, (r.normal(0, .004), r.normal(0, .003), 5, r.random() * 6), r.normal(0, 1), r.random() * 2)
    for k in range(SLOTS):
        u0 = (cap + k * cw) / S; W = cw / S; g = 0 if k < 3 else 1 if k < 6 else 2
        if look.get("tuft"): tufts(look, k, r, strand, u0, W, S); continue
        n = (230, 110, 14)[g]; c = r.uniform(-.2, .2)
        # a few locks that draw together at their ends
        L = np.sort(r.uniform(.12, .88, (6, 5, 3)[g]))
        def solid(x, w, end, bend):    # the body of a lock, so it holds together from far away
            t = np.linspace(0, 1, 30); mid = u0 + W * (x + bend * np.sin(t * 5 + k)); half = W * w / 2 * smooth(-.01, .16, t) * (1 - .30 * smooth(.35, .85, t)) * np.sqrt(np.clip(1 - np.clip((t - .84) / .16, 0, 1) ** 2, 0, 1)); yy = .012 + t * (end - .012)
            for d, f in ((da, 255), (dh, 1.0), (dt, float(r.normal(0, .15)))): d.polygon([(a * S, b * S) for a, b in np.r_[np.stack([mid - half, yy], 1), np.stack([mid + half, yy], 1)[::-1]]], fill=f)
        if g == 0: solid(.5, .80, .93, .0); solid(.35, .45, .98, .02); solid(.66, .42, .90, .02)
        elif g == 1: solid(.34, .46, .95, .03); solid(.68, .40, .86, .03)
        else: solid(.40, .13, .92, .04); solid(.64, .10, .80, .05)
        for i in range(n):
            x = r.beta(1.5, 1.5) if g == 0 else r.uniform(.05, .95); l = L[np.argmin(np.abs(L - x + r.normal(0, .06)))]
            d = (l - x) * r.uniform(.3, .85); wide = S / 2048 * (r.uniform(2.4, 6.5) if g < 2 else r.uniform(3.0, 5.0))
            y0 = r.uniform(0, .06) if g < 2 else r.uniform(0, .08); y1 = min(1, r.normal((.93, .86, .82)[g], .06)) - .22 * abs(x - .5) * (g < 2)
            strand(u0 + .002, u0 + W - .002, u0 + W * (.04 + .92 * x), wide, y0, y1, (W * d * .92, W * r.normal(0, .018), r.uniform(4, 8), r.random() * 6), r.normal(0, 1) + .5 * np.sin(l * 40 + k), r.random() * 3)
    h, a, t = np.asarray(H, float), np.asarray(A, float) / 255, np.asarray(T, float)
    hit = a > .5; i = nd.distance_transform_edt(~hit, return_distances=False, return_indices=True); t = t[i[0], i[1]]; h2 = h[i[0], i[1]]
    v, u = np.mgrid[0:S, 0:S] / S
    fine = nd.gaussian_filter(r.normal(size=(S, S)), (40, .8)); fine /= fine.std(); wide = nd.gaussian_filter(r.normal(size=(S, S)), (160, 16)); wide /= wide.std()
    q = np.clip(.54 + .085 * t + .05 * fine + .075 * wide + .05 * (h2 - 1.5), 0, 1)
    c = mix(np.broadcast_to(lo, (S, S, 3)), mid, smooth(.05, .55, q)); c = mix(c, hi, smooth(.5, 1.0, q))
    c = c * (1 - look.get("root", .3) * smooth(.16, .0, v))[..., None]; c = mix(c, hi, look.get("tip", .25) * smooth(.4, .95, v) * (u * S > cap)); c[u * S < cap] *= look.get("cap_k", .80)
    for k in range(SLOTS):    # inner cards are deeper in colour
        m = (u >= (cap + k * cw) / S) & (u < (cap + (k + 1) * cw) / S); c[m] *= (.90, .96, 1.0, .98, 1.02, .97, 1.03, 1.0)[k]
    e = (u * S < cap) & (v < .05); a[e] = np.where(v[e] > .012 + .02 * smooth(-1, 1.2, fine[e]) + .008 * np.sin(u[e] * 90), 1, 0); a[(u * S < cap) & (v >= .05)] = 1
    g = nd.gaussian_filter(np.where(hit, h, 0) + .4 * fine, (2.5, .9)); gy, gx = np.gradient(g); N = np.stack([-gx * .55, gy * .3, np.ones_like(g)], -1); N /= np.linalg.norm(N, axis=-1, keepdims=True)
    return np.clip(c, 0, 1), a, N * .5 + .5


# side, place along the part, length, lean over the face, where it ends
FRAME = [(1, .01, .20, 5, 62), (1, .03, .62, 3, 55), (1, .06, .74, 1, 50), (1, .09, .80, 0, 57), (1, .12, .84, 0, 66), (-1, .01, .24, 6, 60), (-1, .03, .75, 3, 50), (-1, .05, .90, 2, 44), (-1, .07, .84, 1, 48),
         (-1, .09, .95, 0, 52), (-1, .11, .90, 0, 56), (-1, .13, .97, 0, 62), (-1, .15, .93, 0, 68)]


class Mane(Hair):
    CAP = .25

    def card(s, P, N, w, slot, W, seg=2, bow=.12, v1=1.0, C=None, prof=None):
        """A strip along P facing N. w: full width."""
        n = len(P); t = np.linspace(0, 1, n); T, S, M = geo.frames(P, N); p = prof(t) if prof else .45 + .55 * smooth(0, .25, t) - .25 * smooth(.7, 1, t)
        x = np.linspace(-1, 1, seg + 1); V = np.concatenate([[P[i] + S[i] * w / 2 * p[i] * a - M[i] * w * bow * p[i] * a * a for a in x] for i in range(n)])
        cw = (1 - s.CAP) / SLOTS; u = s.CAP + cw * (slot + .02 + .96 * (x + 1) / 2); f = 1 if s.rng.random() < .5 else -1
        l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; UV = np.stack([np.tile(u[::f], n), np.repeat(.998 - l / l[-1] * .99 * v1, seg + 1)], 1)
        F = geo.grid(n, seg + 1); f = F[0]
        if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ M[0] < 0: F = [q[::-1] for q in F]
        s._add(V, F, [UV[f] for f in F], np.repeat(W, seg + 1, 0), np.repeat(C, seg + 1, 0) if C is not None else None)

    def part(s, look, name="hair"):
        c, a, n = strands_picture(look, look.get("size", 2048)); V = np.concatenate(s.V); k = look.get("round", .6)
        o = V - np.concatenate(s.C); o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-6)
        N = geo.vnormals(V, s.F); N = N * np.where((N * o).sum(1, keepdims=True) < 0, -1, 1) * (1 - k) + o * k
        p = Part(name, V, s.F, s.U, np.concatenate(s.W), {}, dict(color=c, alpha=a, normal=n, normal_k=.7, rough=look.get("rough", .5), double=True, cut=look.get("cut", .45)))
        p.n = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-6); return p


def fringe_picture(look, w=2048, h=256):
    """Short fine hair along the hairline. Left to right is the way round the head, the skin is at the bottom."""
    S = 2; f0, f1, f2 = look.get("fringe_y", (.10, .34, .75)); ue = look.get("uneven", 0); r = np.random.default_rng(9); lo, mid, hi = (rgb(c) for c in look.get("fringe_col", look["col"])); A = Image.new("L", (w * S, h * S), 0); T = Image.new("F", (w * S, h * S), 0.0); da, dt = ImageDraw.Draw(A), ImageDraw.Draw(T)
    for _ in range(look.get("fringe", 5200)):
        x = r.random(); u0 = ue; ue = ue * (1 if not look.get("part_even") else 1 - np.exp(-((x - .5) / .10) ** 2)); y0 = f0 + f1 * r.random() ** f2 + .05 * np.sin(x * 50) + .03 * np.sin(x * 131) + ue * (.07 * np.sin(x * 23 + 1) + .05 * np.sin(x * 79)); L = r.uniform(*look.get("fringe_len", (.35, .75))) * (1 - .35 * ue * r.random()); y0 = y0 + (look["fringe_up"] * r.random() ** 2 if "fringe_up" in look else 0); L = L * (1 if not look.get("part_even") else 1 - .75 * np.exp(-((x - .5) / .022) ** 2)); ue = u0; s = np.clip((x - look.get("part_u", .57)) * 7, -1, 1) if "fringe_lean" not in look else look["fringe_lean"] * (np.sign(x - look["part_u"]) * r.uniform(.3, 1.5) + r.normal(0, .35)); q = np.linspace(0, 1, 7)
        px = (x + s * .030 * q ** 1.4 * L / .5 + r.normal(0, .002) * q) * w * S; py = (1 - y0 - L * q) * h * S;
        if "fringe_sweep" in look:    # the hair rises from the skin and turns away from the part
            far, up = look["fringe_sweep"]; k = smooth(0, .05, abs(x - look["part_u"])) * .85 + .15; px = (x + np.sign(x - look["part_u"]) * far * k * r.uniform(.6, 1.3) * q ** 1.5 + r.normal(0, .003) * q) * w * S; py = (1 - y0 - L * up * np.sin(np.pi / 2 * q) * (1.25 - .25 * k)) * h * S
        wd = r.uniform(1.6, 3.2) * look.get("fringe_w", 1) * S * np.array([.45, .8, 1, 1, 1, 1, 1]); tone = float(r.normal(0, 1))
        for i in range(6): da.line([(px[i], py[i]), (px[i + 1], py[i + 1])], fill=int(255 * min(1, .55 + i * .15)), width=max(1, int(wd[i]))); dt.line([(px[i], py[i]), (px[i + 1], py[i + 1])], fill=tone, width=max(1, int(wd[i])))
    a = np.asarray(A.resize((w, h), Image.LANCZOS), float) / 255; t = np.asarray(T.resize((w, h), Image.BILINEAR), float); v = 1 - np.mgrid[0:h, 0:w][0] / h
    a = a * smooth(1.0, .82, v); q = np.clip(.60 + .13 * t, 0, 1); c = mix(np.broadcast_to(lo, (h, w, 3)), mid, smooth(.05, .55, q)); return np.clip(mix(c, hi, smooth(.5, 1, q)), 0, 1), a


def fringe(h, look):
    """The strip that carries it: starts on the skin and climbs on to the hair."""
    sk = h.skull; ln = line(look["line"]); n, m = 72, 6; az = np.linspace(-104, 104, n); V = []; U = []
    for j, x in enumerate(np.linspace(0, 1, m)):
        el = ln(np.abs(az)) + (look.get("strip_low", -5.5) + 21 * x); d = direction(az, el); V.append(sk.at(d, look.get("strip_at", .0007) + look.get("strip", .0085) * smooth(.25, 1, x))); U.append(np.stack([np.linspace(.002, .998, n), np.full(n, .01 + .98 * x)], 1))
    V, U = np.concatenate(V), np.concatenate(U); F = geo.grid(m, n); f = F[0]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - sk.C) < 0: F = [q[::-1] for q in F]
    c, a = fringe_picture(look); W = np.zeros((len(V), len(h.names))); W[:, h.names.index("head")] = 1
    return Part("hairline", V, F, [U[f] for f in F], W, {}, dict(color=c, alpha=a, rough=look.get("rough", .5), double=True, blend=True))


def loose_waves(h, look):
    """A soft side part with volume at the crown, swept off the face, long waves mostly behind the shoulders."""
    H = Mane(h); sk = H.sk; r = H.rng; J = h.J; o = sk.eye; neck = J["neck"]; sh = J["l-shoulder"][1]; k = h.st["head"]
    ln = line(look.get("line", HAIRLINE_F)); VOL, BACK = look.get("root_lift", 0), look.get("back", 0); part = look.get("part", 13); b = h.bvh(); D = look.get("dense", 1.0)
    H.cap(ln, look.get("pole", (part * .8, 80)), cols=96, rows=12, lift=look.get("cap_lift", .007), ridge=.0008, k=31, puff=.001)
    low = neck[1] - look.get("long", .25); y0 = sk.C[1] - .012; zc = .5 * (neck[2] + J["spine-3"][2])

    def body(az, y):    # how far the chest or the back is from the middle
        d = np.array([np.sin(np.radians(az)), 0, np.cos(np.radians(az))]); c = np.array([0, y, zc]); q = b.ray_cast((c + d * .6).tolist(), (-d).tolist(), .6)[0]
        return .10 if q is None else float(np.linalg.norm(np.array(q) - c))
    ga = np.arange(-180, 181, 12.0); gy = np.linspace(low - .08, neck[1] + .02, 15)
    R = nd.gaussian_filter(np.array([[min(body(a, y), .185) for a in ga] for y in gy]), (.8, .8), mode=("nearest", "wrap"))
    rb = lambda a, y: nd.map_coordinates(R, [np.clip((y - gy[0]) / (gy[1] - gy[0]), 0, 14), ((a + 180) % 360) / 12], order=1, mode="nearest")
    crown = direction(np.float64(182), np.float64(56)); fore = direction(np.float64(part), np.float64(ln(part)) + 1.0)
    on_part = lambda u: slerp(fore, crown, u)
    # the hair leaves the face open: least azimuth for each height
    FE, FA = [-40, -20, -8, 4, 14, 26, 36, 46], [74, 73, 72, 70, 64, 53, 40, 16]
    runs = []

    def run(top, side, ear, L, lift, w, slot, end=None, front=False, near=0.0, amp=1.0, rows=18, seg=2, rise=.22, ph=None, out=1.0, up=0.0, back=0.0, stand=None):
        """One card from a place on the scalp over the ear at azimuth `ear` down to the shoulder. near: degrees it leans over the face."""
        nt = 26; d1 = direction(np.float64(side * ear), np.float64(-10)); P, Q = [], []; st = look.get("stand", .40) if stand is None else stand
        via = slerp(top, d1, .38) + back * np.array([0, .55, -.60]); via /= np.linalg.norm(via)
        for i in range(nt):
            x = i / (nt - 1); d = slerp(slerp(top, via, x), slerp(via, d1, x), x); a, e = (float(q) for q in angles(d)); lim = np.interp(e, FE, FA) - near
            if abs(a) < lim and e < 50 and x > .02: a = side * (abs(a) + (lim - abs(a)) * smooth(.0, .3, x)); d = direction(np.float64(a), np.float64(e))
            hump = 1 + look.get("crown", .22) * np.sin(np.pi * min(x * 1.6, 1))
            P.append(sk.at(d[None], .0015 + lift * (st + (1 - st) * smooth(0, rise * 1.2, x)) * hump + up * smooth(-.13, .11, x) * (1 - .62 * smooth(.25, .95, x)) + .007 * np.exp(-((a * side - 92) / 16) ** 2) * smooth(18, 2, e))[0]); Q.append(d)
        p = P[-1]; rh = np.hypot(p[0], p[2] - zc); ah = np.degrees(np.arctan2(p[0], p[2] - zc)); a1 = end if end is not None else side * np.interp(ear, [70, 100, 180], look.get("ends", (122, 138, 180)))
        ys = np.linspace(p[1], neck[1] - L, 31)[1:]; g = smooth(p[1], sh + .035, ys); az = ah + ((a1 - ah + 180) % 360 - 180) * g; on = rb(az, ys) + (.013 if front else look.get("clear", .008)) + lift * .8
        rad = rh * (1 - g) + on * g + (.006 + .3 * lift) * out * look.get("body", 1) * np.sin(np.pi * np.clip((p[1] - ys) / .19, 0, 1)); rad = np.maximum(rad, (on - .003) * smooth(sh + .09, sh + .03, ys))
        for a, y, q in zip(az, ys, rad): P.append(np.array([np.sin(np.radians(a)) * q, y, zc + np.cos(np.radians(a)) * q])); Q.append(np.array([np.sin(np.radians(a)), .10, np.cos(np.radians(a))]))
        sm = lambda q, z: np.concatenate([q[:1], nd.gaussian_filter1d(q, z, axis=0, mode="nearest")[1:]]); P, N = sm(np.array(P), 3.2 if front else 1.8), sm(np.array(Q), 3.0)
        l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; N /= np.linalg.norm(N, axis=1, keepdims=True); T = np.gradient(P, axis=0); S = np.cross(T, N); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9)
        # waves in step with their neighbours, stronger towards the ends
        y = P[:, 1]; g = (smooth(o[1] + look.get("wave_top", .03), o[1] - .10, y) * amp * look.get("wave", 1))[:, None]; z = ((o[1] - y) * look.get("freq", 44) + (r.normal(0, look.get("loose", .28)) if ph is None else ph) + side * .6 + ear * .016)[:, None]
        P = P + g * (S * .0135 * np.sin(z) + N * .0080 * (1 + np.cos(z)))
        P = sm(P, 1.4); l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; x = np.linspace(0, 1, rows) ** .95 * l[-1]; P, N = (np.stack([np.interp(x, l, q[:, i]) for i in range(3)], 1) for q in (P, N)); N /= np.linalg.norm(N, axis=1, keepdims=True)
        # the ends fall inside the shoulder joint, so a raised arm does not go through them. Those behind it swing forward when she bends down, and stay closer still
        q = np.abs(P[:, 0]); most = J["l-shoulder"][0] - (.045 if front else .056) - w * .4; soft = .035; t = np.maximum(q - (most - soft), 0); k = smooth(sh + .09, sh + .03, P[:, 1]); q2 = q - k * (t - soft * (1 - np.exp(-t / soft)))
        P = P * [1, 1, 1]; P[:, 0] = np.sign(P[:, 0]) * q2; a = np.degrees(np.arctan2(P[:, 0], P[:, 2] - zc)); rad = np.hypot(P[:, 0], P[:, 2] - zc); add = np.maximum(rb(a, P[:, 1]) + .008 - rad, 0) * (q - q2 > .002) * k; P = P + np.stack([0 * add, 0 * add, np.sign(P[:, 2] - zc) * add], 1)
        runs.append((P, N, w, slot, side, front, seg))
    long = look.get("long", .25)
    # inner layers from the sides and the back of the head
    for cnt, x, lift, w, L in ((20, .90, .003, .046, .88), (22, .60, .006, .046, 1.0)):
        for i in range(int(cnt * D)):
            az = 74 + 212 * (i + r.uniform(.2, .8)) / int(cnt * D); az = az if az < 180 else az - 360; side = 1 if az > 0 else -1
            d = slerp(on_part(.7), direction(np.float64(az), np.float64(ln(abs(az))) + 4), x); run(d, side, max(abs(az), 76), long * L * r.uniform(.88, 1.05), lift, w, int(r.integers(2)), rows=12)
    # outer layers from the part
    for lay, (cnt, lift, w) in enumerate(((20, .009, .048), (26, .0125, look.get("mid_w", .046)), (28, .016, .036))):
        for side in (1, -1):
            for i in range(int(cnt * D)):
                u = np.clip((i + r.uniform(.15, .85)) / int(cnt * D), 0, 1) ** look.get("front_k", 1); d = on_part(u); d = d + np.array([side * r.uniform(-.004, .012 + .006 * lay), 0, 0]); d /= np.linalg.norm(d); ear = 72 + 106 * u ** 1.1 + r.normal(0, 2)
                run(d, side, ear, long * r.uniform(.80, 1.06), lift * r.uniform(.9, 1.1) * (1 - look.get("low_front", 0) * smooth(.35, .0, u)), w * r.uniform(.85, 1.2), int(r.integers(1, 3)) if lay == 0 else int(r.integers(1, 5)), rows=24, rise=.16, out=1.6, up=VOL * (.75 + .25 * lay / 2) * (1 - .35 * u) * (1 - .8 * smooth(.72, 1, u)), back=BACK * (1 - .7 * u))
    # the hairline: fine strands lifted off the forehead and the temples
    for i in range(int(46 * D)):
        az = -64 + 128 * (i + r.uniform(0, 1)) / int(46 * D); side = 1 if az > part else -1; d = direction(np.float64(az), np.float64(ln(abs(az))) + r.uniform(-1.5, 1.0)); far = abs(az - part) / 64
        run(d, side, 73 + 16 * (1 - min(far, 1)) + r.uniform(-1, 5), long * r.uniform(.70, 1.02), .005 + .006 * r.random(), .026, int(r.integers(2, 8)) if not VOL else int(r.integers(1, 6)), rows=21, rise=.28, out=1.5, up=VOL * .9 * (1 - .6 * min(far, 1)), back=BACK * (1 - .5 * min(far, 1)), stand=0.0 if VOL else None)
    # soft short hair along the hairline
    for i in range(look.get("baby", 0)):
        az = -72 + 144 * (i + r.uniform(0, 1)) / look["baby"]; side = 1 if az > part else -1; e0 = float(ln(abs(az))) - r.uniform(.5, 3.0); far = min(abs(az - part) / 40, 1)
        a = direction(np.float64(az), np.float64(e0)); d = slerp(a, slerp(direction(np.float64(side * 92), np.float64(8)), crown, .55 * (1 - far)), np.linspace(0, r.uniform(.22, .36), 6)[:, None])
        runs.append((np.stack([sk.at(q[None], .0006 + .006 * x ** 1.3)[0] for q, x in zip(d, np.linspace(0, 1, 6))]), d, .019, int(r.integers(3, 8)), side, False, 2))
    # pieces that frame the face, one bundle in front of the shoulder, and flying strands
    for side, u, L, near, a1 in look.get("frame", FRAME):
        run(on_part(u), side, 72 - near * look.get("frame_in", 0), long * L * r.uniform(.96, 1.04), look.get("frame_lift", .021) + .004 * r.random(), look.get("frame_w", .034), int(r.integers(1, 6)), end=side * a1, front=True, near=near, up=VOL, back=BACK * .6, rows=30, amp=look.get("frame_wave", 1.1), out=look.get("frame_out", 1.7))
    for i in range(look.get("fly", int(8 * D))): side = 1 if i % 2 else -1; u = r.random(); run(on_part(u), side, 74 + 100 * u, long * r.uniform(.5, 1.1), r.uniform(.016, .020), .024, 6 + i % 2, rows=16, amp=1.25, out=1.5)
    # bones: down the middle of each bundle
    ends = {}
    for g, n in ((0, "hair"), (1, "hairl"), (-1, "hairr")):
        ys = np.linspace(y0, low, 20); a0 = 180 if g == 0 else g * 90; a1 = 180 if g == 0 else g * 125; t = smooth(y0, sh, ys); az = a0 + (a1 - a0) * t; q = np.maximum(.100 * (1 - t) + (rb(az, ys) + .02) * t, .085)
        ends[g] = chain(h, np.stack([np.sin(np.radians(az)) * q, ys, zc + np.cos(np.radians(az)) * q], 1), 4, n)
    full = lambda w: np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))); H.W = [full(w) for w in H.W]
    for P, N, w, slot, side, front, seg in runs:
        x = np.clip((y0 - P[:, 1]) / (y0 - low), 0, 1); m = 1 if front else smooth(.02, .09, np.abs(P[:, 0]))[:, None]
        H.card(P, N, w, slot, full(ends[side](x)) * m + full(ends[0](x)) * (1 - m), seg, C=np.stack([0 * P[:, 0], np.minimum(P[:, 1], sk.C[1]), np.full(len(P), .5 * (sk.C[2] + zc))], 1))
    return H


def tail(h, look):
    """Combed back into a high ponytail with big waves, a few soft locks at the temples."""
    H = Mane(h); sk = H.sk; r = H.rng; ln = line(look.get("line", HAIRLINE_F)); tie = (180, 38); td = direction(*map(np.float64, tie)); k = h.st["head"]; head = h.names.index("head")
    H.cap(ln, tie, cols=96, rows=12, lift=.009, ridge=.0010, k=31, stop=.97)
    T = sk.at(td[None], .012)[0]; ctl = T + np.array([(0, 0, 0), (0, .028, -.046), (0, .012, -.100), (0, -.070, -.140), (0, -.17, -.144), (0, -.26, -.122), (0, -.33, -.130)]) * k * .82
    ts = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ctl, axis=0), axis=1))]; core = CubicSpline(ts / ts[-1], ctl); wt = chain(h, core(np.linspace(0, 1, 40)), 4)
    full = lambda w: np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))); H.W = [full(w) for w in H.W]
    on_head = lambda n: np.eye(len(h.names))[np.full(n, head)]; mid = lambda P: np.broadcast_to(sk.C, P.shape)
    # combed strands from the hairline to the band
    for cnt, x0, lift, w in ((44, .0, .010, .040), (34, .22, .0135, .040), (24, .42, .0155, .036)):
        for i in range(cnt):
            az = -180 + 360 * (i + r.uniform(.2, .8)) / cnt; a = direction(np.float64(az), np.float64(ln(abs(az))) + r.uniform(-1.0, .6)); q = np.linspace(x0 * r.uniform(.7, 1.3), .985, 13); d = slerp(a, td, q[:, None])
            P = np.array([sk.at(e[None], (.0008 if x0 == 0 else .004) + (lift - .003) * smooth(0, .22, x - q[0]) * (1 - .35 * smooth(.8, 1, x)) + r.uniform(0, .0012))[0] for e, x in zip(d, q)])
            H.card(P, d, w * r.uniform(.85, 1.15), int(r.integers(1, 5)), on_head(13), 2, C=mid(P), prof=lambda t: .75 + .25 * smooth(0, .3, t) - .5 * smooth(.6, 1, t), v1=.8)
    # the tail: waves in step, thick to the end
    prof = PchipInterpolator([0, .07, .25, .55, .85, 1], [.010, .021, .040, .044, .032, .018]); m = 22; x = np.linspace(0, 1, m); X = np.array([1.0, 0, 0])
    for ring, cnt, w in ((.35, 7, .050), (.75, 12, .050), (1.0, 18, .046)):
        for i in range(cnt):
            ph = 2 * np.pi * (i + r.uniform(-.2, .2)) / cnt; q = x * r.uniform(.86, 1.0); c = core(q); tg = core(q, 1); tg /= np.linalg.norm(tg, axis=1, keepdims=True); up = np.cross(tg, X); a = ph + .5 * q
            o = X * np.cos(a)[:, None] + up * np.sin(a)[:, None]; g = smooth(.12, .5, q)[:, None]; z = (q * 15 + r.normal(0, .15))[:, None]
            P = c + o * (prof(q) * ring)[:, None] + g * (X * .012 * np.sin(z) + o * .007 * (1 + np.cos(z)))
            H.card(P, o, w * r.uniform(.85, 1.15), int(r.integers(0, 6)), full(wt(q)), 2, C=c)
    # the band round it
    a = np.linspace(0, 2 * np.pi, 15)[:-1]; b = np.linspace(0, 2 * np.pi, 9)[:-1]; ax = core(.03, 1); ax /= np.linalg.norm(ax); s2 = np.cross(ax, X); c0 = core(.035)
    H.band = (np.array([c0 + (X * np.cos(p) + s2 * np.sin(p)) * (.021 + .008 * np.cos(q)) + ax * .010 * np.sin(q) for p in a for q in b]), geo.grid(14, 8, True) + [[13 * 8 + j, 13 * 8 + (j + 1) % 8, (j + 1) % 8, j] for j in range(8)])
    # soft locks at the temples, in front of the ears
    for side in (1, -1):
        for az, el, L, w, z0 in ((50, 25, .150, .024, 0), (56, 18, .175, .026, .3), (62, 9, .130, .022, .6)):
            q = np.linspace(0, 1, 18); s0 = sk.at(direction(np.float64(side * az), np.float64(el))[None], .003)[0]; e1 = sk.at(direction(np.float64(side * 76), np.float64(-6))[None], .012)[0]; e2 = e1 + np.array([side * .002, -L * .55, .004]); e3 = e1 + np.array([-side * .004, -L, .010])
            P = CubicSpline([0, .38, .72, 1], np.array([s0, e1, e2, e3]))(q); N = P - sk.C; N[:, 1] *= .2; N /= np.linalg.norm(N, axis=1, keepdims=True); S = np.cross(np.gradient(P, axis=0), N); S /= np.linalg.norm(S, axis=1, keepdims=True)
            g = smooth(.25, .6, q)[:, None]; z = (q * 8 + z0)[:, None]; P = P + g * (S * .006 * np.sin(z) * side + N * .004 * (1 + np.cos(z))); H.card(P, N, w, int(r.integers(1, 6)), on_head(18), 2, C=mid(P))
    return H


def short_crop(h, look):
    """Short thick hair: cropped close at the sides and the back, a little longer on top and brushed forward to a short uneven fringe."""
    H = Mane(h, h.skull); sk = H.sk; r = H.rng; ln = line(look.get("line", HAIRLINE_M)); crown = look.get("crown", (165, 64)); cd = direction(*map(np.float64, crown)); head = h.names.index("head")
    H.cap(ln, crown, cols=96, rows=11, lift=look.get("cap_lift", .0045), ridge=.0008, k=33, wave=.5); on_head = np.eye(len(h.names))[np.full(6, head)]; R = float(np.linalg.norm(sk.at(cd[None], 0)[0] - sk.C)); top_l, side_l = look.get("top", .046), look.get("sides", .015)
    for x, cnt in ((1.0, 74), (.93, 72), (.84, 68), (.74, 62), (.63, 54), (.51, 46), (.39, 36), (.27, 26), (.15, 16), (.04, 8)):
        cnt = int(cnt * look.get("dense", 1))
        for i in range(cnt):
            az = -180 + 360 * (i + r.uniform(0, 1)) / cnt; e0 = direction(np.float64(az), np.float64(ln(abs(az))) + r.uniform(-.5, 1.5)); d = slerp(cd, e0, np.clip(x + r.uniform(-.04, .04), 0, 1)); el = float(angles(d)[1])
            t = float(smooth(30, 58, el + 16 * smooth(70, 30, abs(az)))); bk = look.get("back_l", 0) * float(smooth(95, 135, abs(az))) * (1 - t); front = float(smooth(62, 30, abs(az)) * smooth(.72, .95, x)); L = (side_l + bk + (top_l - side_l) * t) * r.uniform(.72, 1.2) * (1 - .25 * front * r.random())
            away = d * (cd @ d) - cd; away /= max(np.linalg.norm(away), 1e-6); fwd = np.array([r.normal(look.get("sweep", .22), look.get("mess", .30)), .10, 1.0]); f = away * (1 - .55 * t) + fwd * .75 * t + np.cross(d, away) * r.normal(0, .16 + look.get("cross", .40) * t + 14 * bk)
            over = .0026 * float(smooth(95, 135, abs(az))) * (1 - t) if look.get("back_l") else 0; up = (.0010 + .0050 * r.random() if bk else 0) + .0010 + (look.get("side_up", .0045) + look.get("top_up", .017) * t + look.get("front_up", .010) * front) * r.uniform(.6, 1.25); n = 4 if t < .3 and look.get("back_l") else 6; P, N = [], []; e = d
            for u in np.linspace(0, 1, n):
                P.append(sk.at(e[None], .0012 + over + .0035 * t + up * (u ** .8 if look.get("top_up", 1) > .01 else np.sin(min(u * 1.25, 1) * 2.2) / .81 * .8))[0]); N.append(e); g = f - e * (f @ e); e = e + g / max(np.linalg.norm(g), 1e-6) * L / (n - 1) / R; e = e / np.linalg.norm(e)
            P, N = np.array(P), np.array(N)
            H.card(P, N, (.017 + .012 * t) * look.get("card", 1) * r.uniform(.75, 1.3), int(r.integers(0, 7)), on_head[:n], 2, C=np.broadcast_to(sk.C, P.shape), prof=lambda t: .85 + .15 * smooth(0, .3, t) - look.get("narrow", .72) * smooth(.45, 1, t))
    # the back lies like tiles: every row covers the roots of the next one down, so the base never shows
    for x in np.linspace(.10, .97, look.get("tiles", 0)):
        m = max(5, int(34 * np.sin(min(x, .75) * np.pi / 1.5)))
        for i in range(m):
            az = float(-180 + 180 * (i + r.uniform(0, 1)) / m + 90) % 360 - 180 if x < .3 else (95 + 170 * (i + r.uniform(0, 1)) / m + 180) % 360 - 180
            d = slerp(cd, direction(np.float64(az), np.float64(ln(abs(az))) + 1.5), np.clip(x + r.uniform(-.03, .03), 0, 1)); away = d * (cd @ d) - cd; away /= max(np.linalg.norm(away), 1e-6)
            f = away + np.cross(d, away) * (r.normal(0, .30) + .5 * smooth(.35, .10, x)); L = r.uniform(.024, .034) * (1 - .35 * smooth(.8, .97, x)); up = r.uniform(.0035, .0085) * (1 - .3 * smooth(.8, .97, x)); P, N, e = [], [], d
            for u in np.linspace(0, 1, 4): P.append(sk.at(e[None], .0030 + up * np.sin(min(u * 1.1, 1) * np.pi * .60))[0]); N.append(e); g = f - e * (f @ e); e = e + g / max(np.linalg.norm(g), 1e-6) * L / 3 / R; e = e / np.linalg.norm(e)
            H.card(np.array(P), np.array(N), r.uniform(.013, .020), int(r.integers(0, 7)), on_head[:4], 2, bow=.05, C=np.broadcast_to(sk.C, (4, 3)), prof=lambda t: .85 + .15 * smooth(0, .3, t) - .45 * smooth(.45, 1, t))
    # single locks that stand off: a whirl at the crown, the back of the head, the nape and over the ears
    for i in range(look.get("stray", 0)):
        z = (0, 1, 0, 2, 1, 3)[i % 6]; az, el = ((r.uniform(-180, 180), r.uniform(44, 86)), (r.choice((-1, 1)) * r.uniform(110, 180), r.uniform(8, 62)), (r.choice((-1, 1)) * r.uniform(118, 180), 0), (r.choice((-1, 1)) * r.uniform(62, 112), r.uniform(14, 44)))[z]
        el = float(ln(abs(az))) + r.uniform(.5, 6) if z == 2 else max(el, float(ln(abs(az))) + 4); d = direction(np.float64(az), np.float64(el)); away = d * (cd @ d) - cd; away /= max(np.linalg.norm(away), 1e-6); side = np.cross(d, away)
        f = away * (.55, .9, .9, .8)[z] + side * (r.uniform(.5, 1.3) if z == 0 else r.normal(0, .55)) + np.array([0, .15 if z == 0 else -.35, .35 * (z == 3)]); big = z < 2 and i % 3 == 0; L = (1.55 if big else 1) * (.036, .026, .020, .016)[z] * r.uniform(.8, 1.3); lift = (1.4 if big else 1) * (.015, .0110, .0060, .0065)[z] * r.uniform(.6, 1.3); P, N, e = [], [], d
        for u in np.linspace(0, 1, 4): P.append(sk.at(e[None], .0032 + lift * np.sin(min(u * 1.15, 1) * np.pi * .62))[0]); N.append(e); g = f - e * (f @ e); e = e + g / max(np.linalg.norm(g), 1e-6) * L / 3 / R; e = e / np.linalg.norm(e)
        P, N = np.array(P), np.array(N); H.card(P, N, r.uniform(.008, .014) * (1.8 if big else 1), int(r.integers(3 if big else 4, 6 if big else 8)), on_head[:4], 2, C=np.broadcast_to(sk.C, P.shape), prof=lambda t: .7 + .3 * smooth(0, .3, t) - .85 * smooth(.35, 1, t))
    return H
