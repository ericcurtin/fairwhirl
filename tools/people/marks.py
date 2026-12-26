# SPDX-License-Identifier: Apache-2.0
"""Drawn emblems and lettering. All original."""
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

# block letters as strokes on a 4 by 6 grid
GLYPH = {"0": ["0040460600"], "7": ["064630"], "3": ["0040460620264600"], "G": ["46060040432343"], "I": ["2026"], "L": ["060040"], "M": ["0006234640"],
         "O": ["0040460600"], "R": ["00064643032340"], "W": ["0600234046"], "A": ["0006464000", "0343"], "U": ["06004046"], "S": ["464606034340000"[:14]],
         "E": ["46060040", "0333"], "P": ["0006464303"], "T": ["0646", "2620"], "N": ["00064046"]}


def _cut(p, r):
    """Cuts the corners of a stroke for the sports lettering look."""
    o = [p[0]]
    for a, b, c in zip(p[:-2], p[1:-1], p[2:]):
        a, b, c = map(np.array, (a, b, c)); u, v = a - b, c - b
        lu, lv = np.linalg.norm(u), np.linalg.norm(v)
        o += [tuple(b + u / lu * min(r, lu / 2)), tuple(b + v / lv * min(r, lv / 2))]
    return o + [p[-1]]


def text(d, s, x, y, w, h, gap, th, fill, r=.6):
    """Draws a word with its lower left corner at x, y (y down)."""
    for c in s:
        cw = w * (.35 if c == "I" else 1.15 if c in "MW" else 1)
        if c == "3": P = [[(0, 6), (4, 6), (4, 0), (0, 0)], [(1.2, 3), (4, 3)]]
        elif c == "S": P = [[(4, 6), (0, 6), (0, 3.1), (4, 2.9), (4, 0), (0, 0)]]
        elif c == "R": P = [[(0, 0), (0, 6), (4, 6), (4, 2.8), (0, 2.8)], [(1.8, 2.8), (4, 0)]]
        elif c == "W": P = [[(0, 6), (.8, 0), (2, 3.6), (3.2, 0), (4, 6)]]
        elif c == "M": P = [[(0, 0), (0, 6), (2, 2.6), (4, 6), (4, 0)]]
        elif c == "C": P = [[(4, 6), (0, 6), (0, 0), (4, 0)]]
        elif c == "D": P = [[(0, 0), (0, 6), (2.6, 6), (4, 4.5), (4, 1.5), (2.6, 0), (0, 0)]]
        elif c == "A": P = [[(0, 0), (0, 6), (4, 6), (4, 0)], [(0, 2.6), (4, 2.6)]]
        elif c == "I": P = [[(2, 0), (2, 6)]]
        else: P = [[(int(q[i]), int(q[i + 1])) for i in range(0, len(q) - 1, 2)] for q in GLYPH.get(c, [])]
        for p in P:
            loop = p[0] == p[-1] and len(p) > 3
            if loop: p = [((p[0][0] + p[1][0]) / 2, (p[0][1] + p[1][1]) / 2)] + p[1:-1] + [p[0], ((p[0][0] + p[1][0]) / 2, (p[0][1] + p[1][1]) / 2)]
            sharp = c in "MWD"
            q = [(x + (a / 4 * cw if c != "I" else cw / 2), y - b / 6 * h) for a, b in (p if sharp else _cut(p, r))]
            d.line(q, fill=fill, width=int(th), joint="curve")
            for a, b in (q[0], q[-1]):
                d.rectangle([a - th / 2, b - th / 2, a + th / 2, b + th / 2], fill=fill) if not sharp and not loop else d.ellipse([a - th / 2, b - th / 2, a + th / 2, b + th / 2], fill=fill)
        x += cw + gap
    return x


def width(s, w, gap): return sum(w * (.35 if c == "I" else 1.15 if c in "MW" else 1) + gap for c in s) - gap


def number(s, size=1024):
    """Two masks, outline and fill, for a big number."""
    out = []
    for k in (.30, .19):
        im = Image.new("L", (size, size), 0); d = ImageDraw.Draw(im)
        w, g, h = size * .24, size * .17, size * .66
        text(d, s, (size - width(s, w, g)) / 2, size * .83, w, h, g, size * k * .5, 255, .8); out.append(np.asarray(im, float) / 255)
    return out


def word(s, W=1024, H=192):
    im = Image.new("L", (W, H), 0); d = ImageDraw.Draw(im)
    w = H * .42; g = H * .34
    while width(s, w, g) > W * .92: w *= .95; g *= .95
    text(d, s, (W - width(s, w, g)) / 2, H * .82, w, H * .62, g, H * .19, 255, .9)
    return np.asarray(im, float) / 255


def walrus(teal, cream, orange, size=1024):
    """The Rustport Walruses crest: a cross walrus over two crossed sticks. RGBA 0..1."""
    S = 2; n = size * S
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    c = lambda a, k=1.0: tuple(int(min(max(x * k, 0), 1) * 255) for x in a) + (255,)
    P = lambda q: [(x * n, y * n) for x, y in q]
    E = lambda x, y, rx, ry, f: d.ellipse([(x - rx) * n, (y - ry) * n, (x + rx) * n, (y + ry) * n], fill=f)
    dark = (.05, .17, .19); hide = (.56, .33, .22); hide2 = (.72, .46, .32)
    # crossed sticks
    for m in (1, -1):
        X = lambda x: .5 + m * (x - .5)
        for w, f in ((.062, c(dark)), (.036, c(orange))):
            d.line(P([(X(.13), .10), (X(.80), .86)]), fill=f, width=int(w * n))
            d.line(P([(X(.795), .855), (X(.93), .845)]), fill=f, width=int((w + .018) * n))
            for q in ((X(.13), .10), (X(.93), .845)): E(q[0], q[1], w / 2, w / 2, f)
    # head
    def head(g, f):
        d.polygon(P([(.5 + sx * (x + g * np.sign(x)), y + g * sy) for sx, x, y, sy in
                     [(1, 0, .10, -1), (1, .12, .115, -1), (1, .215, .20, -.7), (1, .265, .33, 0), (1, .30, .46, 0), (1, .345, .60, .2), (1, .30, .73, .8), (1, .16, .79, 1), (1, 0, .80, 1),
                      (-1, .16, .79, 1), (-1, .30, .73, .8), (-1, .345, .60, .2), (-1, .30, .46, 0), (-1, .265, .33, 0), (-1, .215, .20, -.7), (-1, .12, .115, -1)]]), fill=f)
    head(.045, c(cream)); head(.022, c(dark)); head(0, c(hide))
    d.polygon(P([(.42, .13), (.58, .13), (.60, .30), (.5, .36), (.40, .30)]), fill=c(hide2))
    # tusks
    for m in (1, -1):
        X = lambda x: .5 + m * x
        t = [(.055, .60), (.185, .60), (.175, .76), (.135, .90), (.085, .985), (.075, .90), (.060, .76)]
        g = [(.030, .60), (.21, .60), (.200, .77), (.155, .92), (.075, 1.0), (.048, .90), (.036, .76)]
        d.polygon(P([(X(x), min(y, .995)) for x, y in g]), fill=c(dark)); d.polygon(P([(X(x), y) for x, y in t]), fill=c(cream))
        d.polygon(P([(X(.150), .62), (X(.180), .62), (X(.165), .76), (X(.125), .90), (X(.135), .76)]), fill=c(cream, .82))
    # muzzle
    for m in (1, -1):
        E(.5 + m * .125, .565, .150, .115, c(dark)); 
    for m in (1, -1):
        E(.5 + m * .122, .56, .132, .098, c(hide2, 1.12))
        for i, (a, b) in enumerate([(.06, .54), (.11, .51), (.16, .53), (.09, .59), (.15, .595), (.20, .565)]): E(.5 + m * a, b, .0095, .0095, c(dark))
        for k in range(3): d.line(P([(.5 + m * .235, .55 + k * .035), (.5 + m * (.40 - .01 * k), .50 + k * .065)]), fill=c(cream), width=int(.010 * n))
    d.polygon(P([(.435, .435), (.565, .435), (.545, .50), (.5, .525), (.455, .50)]), fill=c(dark))
    # eyes and heavy brows
    for m in (1, -1):
        X = lambda x: .5 + m * x
        E(X(.155), .375, .050, .044, c(cream)); E(X(.140), .380, .024, .026, c(dark)); E(X(.133), .372, .008, .008, c(cream))
        d.polygon(P([(X(.055), .372), (X(.235), .275), (X(.245), .325), (X(.085), .398)]), fill=c(dark))
    im = im.resize((size, size), Image.LANCZOS)
    return np.asarray(im, float) / 255


def stamp(col, img, u, v, k=1.0):
    """Lays an RGBA picture on a colour field. u, v: 0..1 across and up."""
    H, W = img.shape[:2]; m = (u > 0) & (u < 1) & (v > 0) & (v < 1)
    if not m.any(): return col, np.zeros(u.shape)
    from scipy import ndimage as nd
    x, y = u[m] * W - .5, (1 - v[m]) * H - .5
    s = np.stack([nd.map_coordinates(img[..., i], [y, x], order=1, mode="nearest") for i in range(img.shape[2])], -1)
    a = np.zeros(u.shape); a[m] = s[:, 3] * (k[m] if np.ndim(k) else k)
    c = col.copy(); c[m] = c[m] * (1 - a[m])[:, None] + s[:, :3] * a[m][:, None]
    return c, a


def mask_img(m, col): return np.dstack([np.broadcast_to(col, m.shape + (3,)), m])


if __name__ == "__main__":
    import sys
    from paint import rgb
    a = walrus(rgb("0f5a63"), rgb("f6ecd2"), rgb("f07a24"))
    bg = np.ones((1024, 2048, 3)) * rgb("0f5a63")
    bg[:, :1024] = bg[:, :1024] * (1 - a[..., 3:]) + a[..., :3] * a[..., 3:]
    o, f = number("73"); q = bg[:, 1024:]; q = q * (1 - o[..., None]) + rgb("f07a24") * o[..., None]; q = q * (1 - f[..., None]) + rgb("f6ecd2") * f[..., None]
    w = word("RUSTPORT"); q[:192] = q[:192] * (1 - w[..., None]) + rgb("f6ecd2") * w[..., None]
    bg[:, 1024:] = q
    Image.fromarray((bg * 255).astype("uint8")).resize((1024, 512)).save(sys.argv[1])
