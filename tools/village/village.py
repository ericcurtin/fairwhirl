# SPDX-License-Identifier: Apache-2.0
"""Builds the village pieces. Usage: blender -b -P village.py -- <tex dir> <out dir> [names...]"""
import sys, os, math, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import kit
from kit import *
from parts import *
from mathutils import noise

ARG = sys.argv[sys.argv.index("--") + 1:]; TEXD, OUT, ONLY = ARG[0].rstrip("/") + "/", ARG[1].rstrip("/") + "/", ARG[2:]
P = {}
def piece(f): P[f.__name__] = f; return f
C = lambda c: "stucco:" + c
TR = "paint:trim"
def win(xs, z, sh="green", w=.95, h=1.4, **k): return row(xs, z, w, h, sh=sh, trim=k.pop("trim", TR), **k)
def door(x, w=1.15, h=2.35, col="green", arch=1, **k): return [dict(x=x, z=0, w=w, h=h, kind="door", arch=arch, pane="paint:door_" + col, trim=TR, tw=.16, depth=.28, key=arch, **k)]
def french(xs, z, sh="green", w=1.05, h=2.2, **k): return row(xs, z, w, h, kind="french", sh=sh, trim=TR, **k)
def side(w, floors, sh, n=2, z0=1.0, fh=3.1, **k): return [o for f in range(floors) for o in win(spread(w, n), z0 + f * fh, sh, **k)]

# ---------- houses ----------
@piece
def house_01(g):                                        # two storeys, ochre, green shutters, bougainvillea over the door
    m = C("ochre"); f = door(2.2, col="green") + win([5.6], 1.0, "green", box="geranium") + french([2.2], 3.35, "green", balc="geranium", bw=2.5) + win([5.6], 4.1, "green", ang=(2.95, 1.9), box="geranium")
    volume(g, -3.8, -3.2, 3.8, 3.2, 0, 6.1, m, {"f": f, "l": side(6.4, 2, "green"), "r": side(6.4, 2, "green"), "b": side(7.6, 2, "green")}, "gx", bands=(3.15,))
    chimney(g, 2.3, .9, 7.3, .8, m); lamp(g.push(T(-3.8, -3.2)), 3.55, 2.5); vine(g, [(.7, .2), (.75, 1.5), (.95, 2.5), (1.5, 2.95), (2.9, 3.0), (4.3, 2.75)], .3); g.m.pop()
    pot(g, -.55, -3.65, kind="lemon"); pot(g, 1.0, -3.6, r=.18, kind="geranium", h=.35, plant=.3)
@piece
def house_02(g):                                        # narrow, three storeys, rose, blue shutters, balconies
    m = C("rose"); f = door(1.5, col="blue") + win([4.0], 1.0, "blue") + french([1.5, 4.0], 3.35, "blue", w=1.0, box=None) + win([1.5, 4.0], 7.1, "blue", box="geranium"); f[3]["balc"] = "bougain"; f[2]["balc"] = False; f[2] = win([1.5], 4.1, "blue", box="geranium")[0]
    volume(g, -2.75, -3.6, 2.75, 3.6, 0, 9.2, m, {"f": f, "l": side(7.2, 3, "blue"), "r": side(7.2, 3, "blue"), "b": side(5.5, 3, "blue")}, "gy", quoin=TR)
    chimney(g, -1.5, 1.6, 9.9, .9, m); lamp(g.push(T(-2.75, -3.6)), 2.6, 2.6); g.m.pop(); pot(g, -2.3, -4.0, kind="cypress", plant=.5)
@piece
def house_03(g):                                        # tall corner house, cream, brown shutters, loggia on top
    m = C("cream"); f = door(3.6, 1.3, 2.6, "oak") + win([1.4, 5.8], 1.0, "brown") + win([1.4, 5.8], 4.2, "brown", ang=(2.95, 2.95)) + french([3.6], 3.4, "brown", balc="geranium", bw=2.6) + win([1.4, 3.6, 5.8], 7.3, "brown", box="geranium")
    f += [dict(x=x, z=10.05, w=1.75, h=2.15, kind="loggia", arch=1, depth=1.5, trim=TR) for x in (1.4, 3.6, 5.8)]
    volume(g, -3.6, -3.7, 3.6, 3.7, 0, 12.8, m, {"f": f, "l": side(7.4, 4, "brown", 2, 1.0), "r": side(7.4, 4, "brown"), "b": side(7.2, 4, "brown")}, "hip", bands=(3.2, 9.9), plinth=("block", .9))
    with g.push(T(-3.6, -3.7)):
        for x in (1.4, 3.6, 5.8): balustrade(g, (x - .87, .12, 10.05), (x + .87, .12, 10.05), .8, posts=False) if not g.far else None
    chimney(g, -2.0, 1.6, 13.9, .9, m)
@piece
def house_04(g):                                        # L-shape with a roof terrace and pergola, white and sky
    m = C("white"); volume(g, -4.6, -3, .2, 3.4, 0, 6.2, m, {"f": door(3.4, col="blue") + win([1.3], 1.0, "sky", box="geranium") + win([1.3, 3.4], 4.1, "sky"), "l": side(6.4, 2, "sky"), "b": side(4.8, 2, "sky"), "r": win([4.9], 4.1, "sky")}, "gy", bands=(3.15,))
    volume(g, .2, -3.8, 5.2, 3.0, 0, 3.1, m, {"f": [dict(x=1.45, z=0, w=1.7, h=2.4, kind="loggia", arch=1, depth=1.3, trim=TR), dict(x=3.6, z=0, w=1.7, h=2.4, kind="loggia", arch=1, depth=1.3, trim=TR)], "r": side(6.8, 1, "sky")}, None)
    if not g.far:
        for x in (.6, 4.85):
            for y in (-3.4, 2.6): g.box(x - .13, y - .13, 3.1, x + .13, y + .13, 5.5, "stucco:white", .03)
        for y in (-3.4, 2.6): g.box(.3, y - .07, 5.5, 5.2, y + .07, 5.66, "paint:woodl", .015)
        for i in range(9): x = .55 + i * .54; g.box(x - .04, -3.8, 5.66, x + .04, 3.0, 5.78, "paint:woodl")
        for i in range(34): g.clump((g.rng.uniform(.5, 5), g.rng.uniform(-3.6, 1.2), 5.85), .45, .45, .12, 4, .75, "leaf:" + ("wisteria" if i % 3 == 0 else "vine"))
        for i in range(12): x, y = g.rng.uniform(.6, 4.9), g.rng.uniform(-3.7, -2.6); g.card((x, y, 5.35), (0, -1, 0), .75, "leaf:wisteria", 0, (x, 1, 5.6))
    pot(g, .75, -4.2, kind="lemon"); pot(g, 4.75, -4.2, kind="lemon"); chimney(g, -3.4, 1.0, 7.0, .9, m)
@piece
def house_05(g):                                        # corner shop, lemon yellow with awnings
    m = C("lemon"); f = [dict(x=x, z=0, w=1.9, h=2.5, kind="shop", trim=TR, awn="green", depth=.25) for x in (1.7, 4.6)] + door(7.0, 1.1, 2.3, "green") + win([1.7, 4.6, 7.0], 4.2, "green", box="geranium") + win([1.7, 4.6, 7.0], 7.2, "green", h=1.2)
    volume(g, -4.2, -3.4, 4.2, 3.4, 0, 8.9, m, {"f": f, "l": side(6.8, 3, "green"), "r": side(6.8, 3, "green"), "b": side(8.4, 3, "green", 3)}, "hip", bands=(3.45,), plinth=("block", .45))
    chimney(g, 2.0, 1.2, 9.9, .8, m)
    if not g.far:
        for i, x in enumerate((-3.4, -2.6, -1.4)): g.box(x - .3, -4.1, .25, x + .3, -3.65, .5, "paint:woodl", .01); g.clump((x, -3.88, .56), .22, .16, .08, 7, .3, "leaf:" + ("lemon", "geranium", "lemon")[i]); g.box(x - .26, -4.0, 0, x + .26, -3.75, .25, "paint:woodd")
@piece
def house_06(g):                                        # four storeys, terracotta, sage shutters, laundry
    m = C("terracotta"); f = door(1.4, col="oak") + win([3.6, 5.2], 1.05, "sage", w=.85) + [o for k in (1, 2, 3) for o in win([1.4, 3.3, 5.2], 1.0 + 3.05 * k, "sage", w=.85, ang=(2.95, 2.95 if k % 2 else 2.2))]
    f[5] = french([3.3], 3.3, "sage", balc="geranium", bw=2.3)[0]; f[8] = french([3.3], 6.35, "sage", balc="bougain", bw=2.3)[0]
    volume(g, -3.3, -3.3, 3.3, 3.3, 0, 12.1, m, {"f": f, "l": side(6.6, 4, "sage", fh=3.05), "r": side(6.6, 4, "sage", fh=3.05), "b": side(6.6, 4, "sage", fh=3.05)}, "gx", bands=(3.1,), plinth=("block", .6))
    if not g.far: laundry(g, (-3.0, -3.42, 9.6), (3.0, -3.42, 9.6), 2, 7)
    chimney(g, -1.7, 1.0, 13.3, .9, m)
@piece
def house_07(g):                                        # tower house: low wing, lookout tower
    m = C("peach"); volume(g, -4.8, -3, 1.2, 3, 0, 6.0, m, {"f": door(3.0, 1.2, 2.4, "red") + win([1.1, 4.8], 1.0, "wine", box="geranium") + win([1.1, 3.0, 4.8], 4.0, "wine"), "l": side(6, 2, "wine"), "b": side(6, 2, "wine")}, "hip", bands=(3.1,))
    volume(g, .9, -3.6, 4.7, .4, 0, 10.6, C("cream"), {"f": win([1.9], 1.0, "wine") + win([1.9], 4.1, "wine", box="geranium") + [dict(x=x, z=8.0, w=1.05, h=1.8, kind="win", pane="paint:win_wood", arch=1, trim=TR) for x in (1.1, 2.7)],
        "r": win([2], 1.0, "wine") + win([2], 4.1, "wine") + [dict(x=x, z=8.0, w=1.05, h=1.8, arch=1, trim=TR, pane="paint:win_wood") for x in (1.2, 2.8)], "l": [dict(x=x, z=8.0, w=1.05, h=1.8, arch=1, trim=TR, pane="paint:win_wood") for x in (1.2, 2.8)], "b": [dict(x=x, z=8.0, w=1.05, h=1.8, arch=1, trim=TR, pane="paint:win_wood") for x in (1.1, 2.7)]}, "hip", bands=(3.6, 7.6), quoin=TR)
    with g.push(T(-4.8, -3)): vine(g, [(4.0, .1), (4.05, 1.4), (3.9, 2.6), (3.2, 2.95), (2.0, 3.1), (1.9, 3.7)], .3)
    pot(g, -2.7, -3.4, kind="geranium", r=.2, plant=.3, h=.38); chimney(g, -3.3, 1.0, 6.8, .8, m)
@piece
def house_08(g):                                        # fisherman's cottage, sky blue, one and a half storeys
    m = C("sky"); volume(g, -3.6, -2.7, 3.6, 2.7, 0, 3.6, m, {"f": door(3.6, 1.1, 2.2, "blue") + win([1.4, 5.8], .95, "white", box="geranium"), "l": side(5.4, 1, "white") , "r": side(5.4, 1, "white"), "b": side(7.2, 1, "white")}, "gx", pitch=.62)
    for x, s in ((-3.6, -1), (3.6, 1)):
        with g.push(T(x, 0) @ R(s * pi / 2)): opening(g, dict(x=0, z=3.75, w=.7, h=.8, arch=1, trim=TR, depth=-.02), m)
    chimney(g, 2.6, .7, 5.1, .8, C("white")); pot(g, -.95, -3.1, r=.2, kind="lemon"); lamp(g.push(T(-3.6, -2.7)), 4.45, 2.2); g.m.pop()
    if not g.far:
        g.box(1.0, -3.35, .38, 2.6, -2.95, .45, "paint:blue", .01)
        for x in (1.1, 2.4): g.box(x, -3.3, 0, x + .08, -3.0, .38, "paint:blue")
@piece
def house_09(g):                                        # twin gables, mint with outside stairs
    m = C("mint"); volume(g, -4.4, -3, 0, 3, 0, 6.3, m, {"f": [dict(x=2.2, z=0, w=2.2, h=2.5, kind="door", arch=.6, pane="paint:door_oak", trim=TR, depth=.3)] + win([1.2, 3.2], 4.1, "brown", w=.85, box="geranium"), "l": side(6, 2, "brown"), "b": side(4.4, 2, "brown")}, "gy")
    volume(g, 0, -2.2, 4.2, 3, 0, 6.3, C("cream"), {"f": win([1.1], 1.0, "brown") + door(3.1, 1.05, 2.2, "oak", z_=0) + win([1.1], 4.1, "brown"), "r": side(5.2, 2, "brown"), "b": side(4.2, 2, "brown")}, "gy")
    with g.push(T(4.2, -2.2)):                          # steps up along the right side
        with g.push(T(.65, -.4)): stairs(g, 1.2, 14, .2, .29); 
        g.box(.05, 3.66, 0, 1.25, 5.2, 2.8, m, .03); g.box(0, 3.66, 2.8, 1.3, 5.2, 2.92, TR, .02); railing(g, [(1.22, -.35, .1), (1.22, 3.6, 2.85)]) if not g.far else None; railing(g, [(1.22, 3.7, 2.9), (1.22, 5.15, 2.9)]) if not g.far else None
    chimney(g, -3.1, .8, 7.1, .8, m); pot(g, -.3, -3.4, kind="lemon")
@piece
def house_10(g):                                        # palazzo front, ochre and white, wide
    m = C("ochre"); f = door(5.0, 1.6, 2.9, "green") + win([1.3, 2.9, 7.1, 8.7], 1.05, "green", h=1.5, hood=1) + french([5.0], 3.95, "green", w=1.3, h=2.4, balc="geranium", bw=3.4, rail="stone") + win([1.3, 2.9, 7.1, 8.7], 4.5, "green", h=1.6, hood=1) + win([1.3, 2.9, 5.0, 7.1, 8.7], 7.75, "green", h=1.2)
    volume(g, -5, -3.6, 5, 3.6, 0, 9.6, m, {"f": f, "l": side(7.2, 3, "green", fh=3.3), "r": side(7.2, 3, "green", fh=3.3), "b": side(10, 3, "green", 4, fh=3.3)}, "hip", bands=(3.75,), quoin=TR, plinth=("block", .75))
    chimney(g, 2.8, 1.2, 10.7, .9, m); chimney(g, -2.8, 1.2, 10.7, .9, m); pot(g, -1.25, -4.05, kind="cypress", plant=.55); pot(g, 1.25, -4.05, kind="cypress", plant=.55)
@piece
def house_11(g):                                        # stone house with stucco top, teal shutters
    volume(g, -3.4, -3.3, 3.4, 3.3, 0, 8.9, C("cream"), {"f": [dict(x=1.9, z=0, w=2.1, h=2.6, kind="shop", arch=.7, trim="block", tw=.22, depth=.35, pane="paint:door_oak")] + win([4.9], 1.05, "teal", trim="block") + win([1.9, 4.9], 4.2, "teal", box="bougain") + win([1.9, 4.9], 7.15, "teal", h=1.15), "l": side(6.6, 3, "teal", fh=3.05), "r": side(6.6, 3, "teal", fh=3.05), "b": side(6.8, 3, "teal", fh=3.05)}, "gx", plinth=("rubble", 3.2), bands=(3.25,))
    with g.push(T(-3.4, -3.3)): vine(g, [(6.4, .1), (6.35, 1.5), (6.2, 2.9), (5.8, 3.7), (4.6, 3.95)], .32, 10)
    chimney(g, 1.9, .9, 10.0, .9, C("cream"))
@piece
def house_12(g):                                        # vaulted white house with dome-topped room and flat terrace
    m = C("white"); volume(g, -4.2, -3, 1.0, 3, 0, 3.4, m, {"f": door(3.6, 1.2, 2.4, "blue") + [dict(x=1.4, z=.9, w=1.0, h=1.5, arch=1, sh=None, trim=None, pane="paint:win_white")], "l": side(6, 1, "blue"), "b": side(5.2, 1, "blue")}, None, parapet=.55)
    volume(g, 1.0, -3.6, 4.8, 3, 0, 6.4, m, {"f": win([1.9], 1.0, "blue", box="bougain") + [dict(x=1.9, z=3.55, w=1.3, h=2.2, kind="french", arch=1, balc="geranium", bw=2.6)], "r": side(6.6, 2, "blue"), "b": side(3.8, 2, "blue"), "l": win([3.4], 4.3, "blue")}, None, parapet=.45)
    with g.push(T(2.9, -.3, 6.4)): n = 24 if not g.far else 12; g.lathe([(1.5, 0), (1.5, .55)], n, m); g.lathe([(1.62, .5), (1.62, .62), (1.5, .66)], n, TR); g.lathe([(1.5 * math.cos(a), .64 + 1.35 * math.sin(a)) for a in (pi / 2 * i / 8 for i in range(9))], n, "paint:blue"); g.lathe([(.07, 1.98), (.05, 2.3), (0, 2.45)], 8, "paint:brass")
    if not g.far: laundry(g, (-4.0, -1.2, 5.3), (.9, -1.2, 5.3), 1, 6); g.tube((-4.0, -1.2, 3.4), (-4.0, -1.2, 5.4), .035, "paint:woodd")
    with g.push(T(-4.2, -3)): vine(g, [(2.55, .1), (2.5, 1.4), (2.6, 2.5), (3.4, 2.85), (4.7, 2.95), (5.2, 3.6)], .3)
@piece
def house_13(g):                                        # small rose villa with veranda
    m = C("rose"); volume(g, -4, -2, 4, 3.4, 0, 6.2, m, {"f": door(4, 1.3, 2.4, "oak") + win([1.5, 6.5], 1.0, "white") + win([1.5, 4, 6.5], 4.15, "white"), "l": side(5.4, 2, "white"), "r": side(5.4, 2, "white"), "b": side(8, 2, "white", 3)}, "hip")
    with g.push(T(-4, -4.4)):
        arc = [dict(x=x, z=0, w=1.7, h=2.35, kind="open", arch=1, trim=TR, depth=.3) for x in (1.3, 4, 6.7)]; wall(g, 8, 0, 2.75, arc, m)
        with g.push(T(8, .3) @ R(pi)): wall(g, 8, 0, 2.75, [dict(a, trim=None, depth=0.0) for a in arc], m)
        for x, a in ((0, -pi / 2), (8, pi / 2)):
            with g.push(T(x, 0 if a > 0 else 2.4) @ R(a)): wall(g, 2.4, 0, 2.75, [dict(x=1.2, z=0, w=1.5, h=2.35, kind="open", arch=1, trim=TR, depth=.3)], m)
        roof(g, 0, 0, 8, 2.4, 2.75, "shed", .3, .35, .25, m); g.quad((0, 0, .03), (8, 0, .03), (8, 2.4, .03), (0, 2.4, .03), "tilefloor"); g.box(0, -.35, -.5, 8, .02, .0, "block", .02)
    chimney(g, 2.2, 1.4, 7.1, .8, m)
    for x in (-3.98, -1.35, 1.35, 3.98): pot(g, x, -4.7, kind="geranium", r=.18, h=.34, plant=.28)

# ---------- landmarks ----------
def belfry(g, w, z0, z1, m, n=1, bell=True):
    """Open bell stage with an arch on each side."""
    h = z1 - z0; o = [dict(x=w / 2, z=z0 + .5, w=w * .46, h=h - 1.0, kind="open", arch=1, trim=TR, depth=.45)]
    for k, (M, L) in sides(-w / 2, -w / 2, w / 2, w / 2).items():
        with g.push(M): wall(g, L, z0, z1, o, m)
    for k, (M, L) in sides(-w / 2 + .45, -w / 2 + .45, w / 2 - .45, w / 2 - .45).items():   # inside faces
        with g.push(M @ T(L, 0) @ R(pi)): wall(g, L, z0, z1, [dict(o[0], x=L / 2, trim=None, depth=0.0)], m)
    g.quad((-w / 2, -w / 2, z0 + .5), (w / 2, -w / 2, z0 + .5), (w / 2, w / 2, z0 + .5), (-w / 2, w / 2, z0 + .5), TR)
    if bell:
        with g.push(T(0, 0, z0 + h * .38)): g.lathe([(.0, .02), (.44, 0), (.46, .06), (.34, .3), (.28, .62), (.16, .74), (0, .78)], 14 if not g.far else 7, "paint:bronze", sharp=60); g.tube((-w / 2 + .3, 0, .9), (w / 2 - .3, 0, .9), .07, "paint:woodd", 6)
def dome(g, r, h, m="dome", n=32, lantern=True, z=0):
    n = n if not g.far else 14; k = 10 if not g.far else 5
    with g.push(T(0, 0, z)):
        g.lathe([(r * math.cos(a), h * math.sin(a)) for a in (pi / 2 * i / k for i in range(k + 1))], n, m, sharp=60)
        if lantern: g.lathe([(r * .2, h * .93), (r * .2, h * 1.18), (r * .25, h * 1.2), (r * .25, h * 1.24)], 8 if g.far else 12, TR); g.lathe([(r * .24, h * 1.24), (r * .16, h * 1.36), (0, h * 1.42)], 8 if g.far else 12, m); g.tube((0, 0, h * 1.4), (0, 0, h * 1.75), .05, "paint:brass", 5); g.tube((-.28, 0, h * 1.62), (.28, 0, h * 1.62), .045, "paint:brass", 5)
@piece
def church(g):
    m, w2 = C("cream"), C("white"); W, D, H = 9.6, 17, 9.4; y0 = -8
    f = [dict(x=W / 2, z=.5, w=2.3, h=4.1, kind="door", arch=1, pane="paint:door_oak", trim=TR, tw=.3, depth=.5, key=1), dict(x=W / 2, z=6.3, w=2.2, h=2.2, kind="win", pane="paint:rose", trim=TR, tw=.22, arch=1, depth=.12, seg=16, sill=False)] + [dict(x=x, z=.9, w=1.0, h=2.6, kind="vent", arch=1, pane=w2, trim=TR, depth=.3) for x in (1.75, W - 1.75)]
    lw = [dict(x=x, z=4.6, w=1.2, h=2.7, arch=1, trim=TR, pane="paint:win_white", depth=.35) for x in (2.4, 6.2, 10.0)]
    volume(g, -W / 2, y0, W / 2, y0 + D, 0, H, m, {"f": f, "l": [dict(o, x=D - o["x"]) for o in lw], "r": lw}, "gy", plinth=("block", .5), pitch=.45, og=-.3)
    with g.push(T(-W / 2, y0)):                         # facade: pilasters, entablature, raised pediment
        for x in (.45, 3.05, W - 3.05, W - .45): g.box(x - .28, -.16, .0, x + .28, 0, 5.5, w2, .03, skip="b"); g.box(x - .36, -.24, 0, x + .36, 0, .5, TR, .03, skip="b"); g.box(x - .36, -.24, 5.2, x + .36, 0, 5.5, TR, .03, skip="b"); g.box(x - .24, -.13, 6.0, x + .24, 0, H, w2, .03, skip="b")
        g.box(-.15, -.34, 5.5, W + .15, 0, 5.75, TR, .04, skip="b"); g.box(-.1, -.2, 5.75, W + .1, 0, 6.0, w2, .02, skip="b"); g.box(-.2, -.42, H - .1, W + .2, .1, H + .2, TR, .05)
        zp = H + .2; rise = W / 2 * .5; q = [(0, -.05, zp), (W, -.05, zp), (W / 2, -.05, zp + rise)]; g.poly(q, w2, [(p[0], p[2]) for p in q]); g.poly([(p[0], .45, p[2]) for p in q[::-1]], w2, [(p[0], p[2]) for p in q[::-1]])
        for s in (0, 1):
            a, b = V((-.35 if not s else W + .35, 0, zp - .05)), V((W / 2, 0, zp + rise + .12)); d = b - a; L = d.length; t = math.atan2(d.z, abs(d.x))
            with g.push(Matrix.Translation(a) @ (S(-1, 1, 1) if s else S(1)) @ R(-t, "Y")): g.box(0, -.4, 0, L + (.1), .5, .24, TR, .04)
        with g.push(T(W / 2, .05, zp + rise + .25)): g.box(-.3, -.3, 0, .3, .3, .4, TR, .03); g.tube((0, 0, .4), (0, 0, 1.9), .07, "paint:iron", 6); g.tube((-.42, 0, 1.4), (.42, 0, 1.4), .07, "paint:iron", 6)
        g.lathe([(0, 0)], 3, TR) if False else None
    for i in range(3): g.box(-3.2 + i * .35, y0 - 1.7 + i * .4, i * .167 - (.8 if i == 0 else 0), 3.2 - i * .35, y0, (i + 1) * .167, "block", .02, skip="bd")
    # crossing with drum and tiled dome
    volume(g, -W / 2 - 1.6, y0 + 10.6, W / 2 + 1.6, y0 + 17.6, 0, H + .4, m, {"l": [dict(x=3.5, z=4.8, w=1.4, h=3, arch=1, trim=TR, depth=.35)], "r": [dict(x=3.5, z=4.8, w=1.4, h=3, arch=1, trim=TR, depth=.35)]}, "hip", pitch=.3, plinth=("block", .5))
    n = 32 if not g.far else 12; zc = H + .6
    with g.push(T(0, y0 + 14.1, zc)):
        g.lathe([(3.7, 0), (3.7, 2.9)], n, m); g.lathe([(3.85, 2.7), (4.0, 2.85), (4.0, 3.1), (3.7, 3.2)], n, TR)
        for i in range(8):
            a = i * pi / 4 + pi / 8
            with g.push(R(a) @ T(0, -3.66)): opening(g, dict(x=0, z=.9, w=.85, h=1.5, arch=1, trim=TR, depth=-.03, tw=.14, sill=False), m)
            with g.push(R(a + pi / 8) @ T(0, -3.62)): g.box(-.2, -.2, 0, .2, .1, 2.75, w2, .03, skip="b")
        dome(g, 3.72, 3.5, z=3.15)
    # apse
    with g.push(T(0, y0 + 17.6) @ R(pi)): g.lathe([(2.8, 0), (2.8, 6.4)], 12 if not g.far else 6, m, -pi / 2, pi / 2); g.lathe([(3.05, 6.3), (3.05, 6.5), (0, 7.9)], 12 if not g.far else 6, "roof", -pi / 2, pi / 2)
    # bell tower
    with g.push(T(-W / 2 - 2.5, y0 + 2.4)):
        w = 3.9; volume(g, -w / 2, -w / 2, w / 2, w / 2, 0, 14.6, m, {"f": door(w / 2, .95, 2.2, "oak") + [dict(x=w / 2, z=z, w=.5, h=1.2, arch=1, trim=TR, pane="paint:dark") for z in (4.2, 8.0)], "l": [dict(x=w / 2, z=z, w=.5, h=1.2, arch=1, trim=TR, pane="paint:dark") for z in (4.2, 8.0)]}, None, bands=(3.4, 7.2, 10.8), quoin=TR, plinth=("block", .6), parapet=0)
        for k, (M, L) in sides(-w / 2, -w / 2, w / 2, w / 2).items():
            with g.push(M @ T(w / 2, -.04, 12.7)): g.box(-1.0, -.05, -1.0, 1.0, .06, 1.0, TR, .03, skip="b"); g.quad((-.92, -.06, -.92), (.92, -.06, -.92), (.92, -.06, .92), (-.92, -.06, .92), "paint:clock")
        g.box(-w / 2 - .25, -w / 2 - .25, 14.5, w / 2 + .25, w / 2 + .25, 14.85, TR, .06); belfry(g, w - .3, 14.8, 18.9, m); g.box(-w / 2 - .15, -w / 2 - .15, 18.8, w / 2 + .15, w / 2 + .15, 19.15, TR, .06)
        for sx in (-1, 1):
            for sy in (-1, 1): 
                with g.push(T(sx * (w / 2 - .3), sy * (w / 2 - .3), 19.15)): g.box(-.22, -.22, 0, .22, .22, .35, TR, .03); g.lathe([(.16, .35), (.2, .5), (.1, .75), (.13, .85), (0, 1.15)], 8, TR)
        g.lathe([(1.35, 19.1), (1.35, 20.1)], 8 if g.far else 16, m); g.lathe([(1.45, 20.0), (1.52, 20.12), (1.4, 20.2)], 8 if g.far else 16, TR); dome(g, 1.4, 1.7, z=20.15, lantern=False, n=16); g.tube((0, 0, 21.8), (0, 0, 23.3), .06, "paint:iron", 5); g.tube((-.4, 0, 22.8), (.4, 0, 22.8), .05, "paint:iron", 5)
@piece
def lighthouse(g):
    n = 32 if not g.far else 12; H = 21.0; r = lambda z: 3.1 - 1.15 * (z / H) ** .8; zs = [0, 1.4] + [1.4 + (H - 1.4) * i / 5 for i in range(1, 6)]
    g.lathe([(4.3, -1.5), (4.2, .25), (4.1, .3), (3.4, .3)], n, "block"); g.lathe([(3.55, .3), (3.45, 1.25), (3.1, 1.4)], n, "block")
    for i in range(5):
        z0, z1 = zs[i + 1], zs[i + 2]; k = 4 if not g.far else 1; g.lathe([(r(z0 + (z1 - z0) * j / k), z0 + (z1 - z0) * j / k) for j in range(k + 1)], n, C("red") if i % 2 else C("white"))
        g.lathe([(r(z0), z0 - .06), (r(z0) + .06, z0 - .04), (r(z0) + .06, z0 + .04), (r(z0), z0 + .06)], n, TR) if not g.far and i else None
    for i, z in enumerate((5.0, 9.0, 13.0, 17.0)):
        with g.push(R(.35 * (-1) ** i + i * .1) @ T(0, -r(z + .6) - .03)): opening(g, dict(x=0, z=z, w=.75, h=1.3, arch=1, trim=TR, tw=.16, depth=.0, sill=True), TR); g.box(-.5, -.02, z - .1, .5, .3, z + 1.4, TR, 0, skip="f")
    with g.push(T(0, -3.35)): g.box(-1.0, -.35, .3, 1.0, .5, 3.1, C("white"), .05, skip="bd", front=None); opening(g.push(T(0, -.36)), dict(x=0, z=.3, w=1.1, h=2.2, kind="door", arch=1, pane="paint:door_red", trim=TR, tw=.18, depth=.01), TR); g.m.pop(); g.box(-1.2, -.55, 3.1, 1.2, .5, 3.3, TR, .04); [g.box(-.9, -1.3 + i * .35, -.6, .9, 0, .1 * (i + 1), "block", .02) for i in range(3)]
    g.lathe([(r(H), H - .5), (r(H) + .2, H - .35), (r(H) + .75, H + .1), (r(H) + .75, H + .32), (0, H + .32)], n, TR)
    if not g.far:
        for i in range(16):
            with g.push(R(i * pi / 8) @ T(0, -r(H))): g.box(-.09, -.62, H - .5, .09, .1, H + .05, TR, .02, skip="b")
    R0 = r(H) + .66; k = 20 if not g.far else 10; pts = [(R0 * math.sin(2 * pi * i / k), -R0 * math.cos(2 * pi * i / k), H + .32) for i in range(k + 1)]; railing(g, pts, 1.05, .2) if not g.far else g.lathe([(R0, H + .32), (R0, H + 1.2)], 10, "paint:iron")
    zl = H + .32; g.lathe([(1.35, zl), (1.35, zl + .8), (1.45, zl + .82), (1.45, zl + .92), (1.3, zl + .94)], 16, C("red")); g.lathe([(1.22, zl + .9), (1.22, zl + 2.7)], 16 if not g.far else 8, "glass")
    g.lathe([(.35, zl + 1.0), (.55, zl + 1.4), (.6, zl + 1.8), (.55, zl + 2.2), (.35, zl + 2.5)], 12, "lamp")
    if not g.far:
        for i in range(8): a = i * pi / 4; p = V((1.25 * math.sin(a), -1.25 * math.cos(a), 0)); g.tube(p + V((0, 0, zl + .9)), p + V((0, 0, zl + 2.7)), .035, "paint:white", 5, caps=False)
        g.lathe([(1.24, zl + 1.76), (1.28, zl + 1.78), (1.28, zl + 1.82), (1.24, zl + 1.84)], 16, "paint:white")
    g.lathe([(1.2, zl + 2.66), (1.62, zl + 2.7), (1.62, zl + 2.82)] + [(1.5 * math.cos(a), zl + 2.84 + 1.15 * math.sin(a)) for a in (pi / 2 * i / 6 for i in range(6))] + [(.18, zl + 4.0)], 24 if not g.far else 10, "paint:red", sharp=50); g.lathe([(.18, zl + 3.95), (.26, zl + 4.15), (.18, zl + 4.35), (.04, zl + 4.42), (.04, zl + 5.3), (0, zl + 5.4)], 10, "paint:iron")
    with g.push(T(7.6, 1.2)):                           # keeper's cottage
        volume(g, -3.4, -2.4, 3.4, 2.4, 0, 3.3, C("white"), {"f": door(3.4, 1.05, 2.15, "red") + win([1.3, 5.5], .95, "wine", box="geranium"), "r": side(4.8, 1, "wine"), "b": side(6.8, 1, "wine")}, "gx", pitch=.55); chimney(g, 1.8, .6, 4.5, .7, C("white"))
@piece
def clubhouse(g):
    a, w2 = C("cream"), C("white"); HW = 9.0; fz = .6
    with g.push(T(0, 0, fz)):
        # main block with arcade and roof terrace
        f = french([2.2, 5.6, 9.0, 12.4, 15.8], 4.35, "green", w=1.25, h=2.35, hood=1)
        volume(g, -HW, -2.5, HW, 7.5, 0, 8.2, a, {"f": [dict(x=x, z=0, w=1.7, h=2.8, kind="french", arch=1, trim=TR) for x in (2.2, 5.6, 9.0, 12.4, 15.8)] + f, "l": side(10, 1, "green", 3, 4.6), "r": side(10, 1, "green", 3, 4.6), "b": side(18, 2, "green", 6, 1.0, 3.6)}, "hip", quoin=TR, bands=(), pitch=.4, oe=.6)
        n = 7; W = HW * 2; xs = [W * (i + .5) / n for i in range(n)]; arc = [dict(x=x, z=0, w=1.9, h=3.0, kind="open", arch=1, trim=TR, tw=.16, depth=.4, key=1) for x in xs]
        with g.push(T(-HW, -5.6)):
            wall(g, W, 0, 3.75, arc, a)
            with g.push(T(W, .4) @ R(pi)): wall(g, W, 0, 3.75, [dict(o, trim=None, depth=0.0, key=0) for o in arc], a)
            for x, t in ((0, -pi / 2), (W, pi / 2)):
                with g.push(T(x, 0 if t > 0 else 3.1) @ R(t)): wall(g, 3.1, 0, 3.75, [dict(x=1.55, z=0, w=1.8, h=3.0, kind="open", arch=1, trim=TR, depth=.4)], a)
            for i in range(n + 1): x = min(max(W * i / n, .2), W - .2); g.box(x - .17, -.1, 0, x + .17, 0, 3.4, w2, .03, skip="b"); g.box(x - .23, -.15, 0, x + .23, 0, .4, TR, .03, skip="b"); g.box(x - .23, -.15, 3.15, x + .23, 0, 3.4, TR, .03, skip="b")
            g.box(-.2, -.3, 3.45, W + .2, 3.1, 3.75, TR, .05); g.quad((0, 0, 3.76), (W, 0, 3.76), (W, 3.1, 3.76), (0, 3.1, 3.76), "tilefloor"); g.quad((0, 3.1, 3.44), (W, 3.1, 3.44), (W, .3, 3.44), (0, .3, 3.44), w2)
            for p, q in (((0, .0, 3.75), (W, .0, 3.75)), ((.05, 3.0, 3.75), (.05, .1, 3.75)), ((W - .05, .1, 3.75), (W - .05, 3.0, 3.75))): balustrade(g, p, q)
        # central pediment with clock, belvedere
        with g.push(T(0, -2.62, 8.2)):
            q = [(-2.6, 0, 0), (2.6, 0, 0), (2.6, 0, .9), (0, 0, 2.2), (-2.6, 0, .9)]; g.poly(q, w2, [(p[0], p[2]) for p in q]); q2 = [(p[0], .5, p[2]) for p in q]; g.poly(q2[::-1], w2, [(p[0], p[2]) for p in q[::-1]])
            for s in (1, -1):
                with g.push(S(s, 1, 1)):
                    g.quad((2.6, 0, 0), (2.6, .5, 0), (2.6, .5, .9), (2.6, 0, .9), w2); t = math.atan2(1.3, 2.6)
                    with g.push(T(2.85, 0, .82) @ R(t, "Y") @ S(-1, 1, 1)): g.box(0, -.18, 0, 3.12, .62, .18, TR, .03)
            g.quad((-.75, -.03, .25), (.75, -.03, .25), (.75, -.03, 1.6), (-.75, -.03, 1.6), "paint:clock") if False else None
            with g.push(T(0, -.02, .95)): g.lathe([(0, 0)], 3, TR) if False else None; k = 28; c = [(.62 * math.cos(2 * pi * i / k), -.03, .62 * math.sin(2 * pi * i / k)) for i in range(k)]; g.poly(c, "paint:clock", [(.5 + .46 * p[0] / .62, .5 + .46 * p[2] / .62) for p in c])
            g.box(-2.8, -.2, -.16, 2.8, .5, .02, TR, .04)
        with g.push(T(0, 2.5, 8.9)):
            volume(g, -2.1, -2.1, 2.1, 2.1, 0, 4.0, w2, {k: [dict(x=x, z=1.5, w=1.05, h=1.9, arch=1, trim=TR, pane="paint:win_white") for x in (1.2, 3.0)] for k in "flrb"}, "hip", found=0, pitch=.5); g.tube((0, 0, 5.1), (0, 0, 8.4), .05, "paint:white", 6); g.lathe([(0, 8.38), (.1, 8.45), (.1, 8.55), (0, 8.62)], 8, "paint:brass")
            for f in (0, .015): p = [(0.05, f, 7.3), (1.5, f - .05, 7.25), (1.5, f - .05, 8.2), (0.05, f, 8.3)]; g.poly(p if not f else p[::-1], "paint:coral")
        # wings
        for s in (-1, 1):
            x0, x1 = (HW, HW + 7.5) if s > 0 else (-HW - 7.5, -HW); o = [dict(x=x, z=0, w=1.6, h=2.6, kind="french", arch=1, trim=TR, sh="green") for x in (1.8, 5.7)]; o.append(dict(x=3.75, z=.9, w=1.0, h=1.6, sh="green", trim=TR, box="geranium"))
            volume(g, x0, -1.2, x1, 6.2, 0, 4.1, a, {"f": o, "l": side(7.4, 1, "green", 2), "r": side(7.4, 1, "green", 2), "b": side(7.5, 1, "green", 2)}, "hip", skip="l" if s > 0 else "r", quoin=TR, pitch=.42)
        for x, y in ((-5, 4.4), (5, 4.4)): chimney(g, x, y, 10.0, 1.0, a, .8)
    # terrace with steps, balustrade, tables under umbrellas
    TW, Y0, Y1 = 17.2, -13.5, -1.2; g.quad((-TW, Y0, fz), (TW, Y0, fz), (TW, Y1, fz), (-TW, Y1, fz), "tilefloor")
    for k, (M, L) in sides(-TW, Y0, TW, Y1).items():
        if k != "b":
            with g.push(M): g.quad((0, 0, -1.5), (L, 0, -1.5), (L, 0, fz), (0, 0, fz), "block"); g.box(-.1, -.1, fz - .12, L + .1, .25, fz + .02, TR, .03)
    for p, q in (((-TW + .15, Y0 + .15), (-2.6, Y0 + .15)), ((2.6, Y0 + .15), (TW - .15, Y0 + .15)), ((-TW + .15, Y1 - .3), (-TW + .15, Y0 + .3)), ((TW - .15, Y0 + .3), (TW - .15, Y1 - .3))): balustrade(g, (*p, fz), (*q, fz))
    for i in range(4): g.box(-2.45, Y0 - 1.5 + i * .37, -.8, 2.45, Y0, .15 * (i + 1), "block", .02, skip="bd")
    for s in (-1, 1): g.box(s * 2.75 - .3, Y0 - 1.5, -.8, s * 2.75 + .3, Y0 + .3, 1.25, TR, .04); pot(g, s * 2.75, Y0 - .9, 1.25, .3, "geranium", .4, .42)
    for i, (x, c) in enumerate(((-13.6, "coral"), (-9.6, "linen"), (-5.6, "coral"), (5.6, "linen"), (9.6, "coral"), (13.6, "linen"))): cafe(g, x, -9.9 + (i % 2) * .8, fz, c)
    for x in (-16.2, -10.4, 10.4, 16.2): pot(g, x, -2.0 if abs(x) > 12 else -6.4, fz, .34, "cypress", .6, .62)
    with g.push(T(-HW, -5.6, fz)): vine(g, [(.4, .2), (.35, 1.8), (.5, 3.2), (1.6, 3.65), (3.6, 3.7)], .33, 9); vine(g, [(17.6, .2), (17.6, 1.8), (17.4, 3.2), (16.2, 3.7)], .33, 9)
def cafe(g, x, y, z, col):
    with g.push(T(x, y, z)):
        parasol(g, 2.6, 1.5, col); g.lathe([(.25, 0), (.25, .03), (.04, .06), (.04, .7), (.5, .71), (.5, .75), (0, .75)][4 if g.far else 0:], 14 if not g.far else 6, "paint:white")
        for i in range(4 if not g.far or g.fine else 0):
            with g.push(R(i * pi / 2 + .5) @ T(0, -.85)): chair(g)
def chair(g):
    if g.far: g.box(-.22, -.22, .4, .22, .22, .46, "paint:woodl"); g.box(-.22, -.24, .5, .22, -.2, .88, "paint:woodl", skip="d"); return
    m = "paint:woodl"; g.box(-.22, -.22, .42, .22, .22, .46, m); g.box(-.22, -.24, .62, .22, -.2, .86, m)
    for a in (-1, 1):
        g.box(a * .2 - .018, -.24, 0, a * .2 + .018, -.2, .88, m); g.box(a * .2 - .018, .18, 0, a * .2 + .018, .22, .43, m)
def parasol(g, h, r, col="coral", col2="linen", n=8, tilt=0):
    """Scalloped market umbrella."""
    g.tube((0, 0, 0), (0, 0, h + .12), .025, "paint:woodl", 4 if g.far else 6); g.far or g.lathe([(0, h + .1), (.05, h + .12), (.04, h + .2), (0, h + .24)], 6, "paint:brass"); zr = h - r * .36
    for i in range(n):
        a, b = 2 * pi * i / n, 2 * pi * (i + 1) / n; m = "paint:" + (col if i % 2 else col2); f = lambda t, q, dz=0: V((r * q * math.sin(t), -r * q * math.cos(t), h - (h - zr) * q ** 1.25 + dz)); k = 2 if g.far else 4
        for j in range(k):
            q0, q1 = 1 - j / k, 1 - (j + 1) / k; s = lambda q: -.04 * q * math.sin(pi * .5); c = [f(a, q0), (f(a, q0) + f(b, q0)) / 2 + V((0, 0, -.05 * q0)), f(b, q0)]; d = [f(a, q1), (f(a, q1) + f(b, q1)) / 2 + V((0, 0, -.05 * q1)), f(b, q1)]
            for u in (0, 1):
                p = [c[u], c[u + 1], d[u + 1], d[u]]; p = p if q1 > 0 else p[:3]; g.poly(p, m); g.poly([v - V((0, 0, .008)) for v in p[::-1]], m)
        e = [f(a, 1), f(b, 1)]; v = V((0, 0, -.16)); mid = (e[0] + e[1]) / 2 + V((0, 0, -.05))
        for p in ([e[0] + v * .7, mid + v, mid, e[0]], [mid + v, e[1] + v * .7, e[1], mid]): g.poly(p, m); g.poly([q * .998 for q in p[::-1]], m)

@piece
def harbour_wall(g):                                    # 20 m quay section, water side is the front, tiles along x
    g.box(-10, 0, -4, 10, 6, 0, "block", skip="dlr"); g.box(-10, -.18, -.35, 10, .5, .06, "block", .05, skip="lr"); g.quad((-10, .5, .01), (10, .5, .01), (10, 6, .01), (-10, 6, .01), "cobble")
    for x in (-7.5, -2.5, 2.5, 7.5):
        with g.push(T(x, .45, .06)): g.lathe([(.2, 0), (.2, .05), (.13, .1), (.12, .32), (.2, .38), (.2, .46), (0, .5)], 12, "paint:iron")
    for x in (-5, 5):
        g.path([(x + .16 * math.sin(t), -.24, -.9 + .16 * math.cos(t)) for t in (2 * pi * i / 12 for i in range(13))], .025, "paint:iron", 5, False)
        for i in range(12): g.box(x - 1.3, -.2, -3.4 + i * .28, x - .9, -.05, -3.36 + i * .28, "paint:iron")
        for s in (-1.3, -.94): g.box(x + s, -.22, -3.5, x + s + .04, -.17, .1, "paint:iron")
    for x in (-8.8, 0, 8.6): g.tube((x, -.32, -1.7), (x, -.32, -.5), .16, "paint:dark", 10)
@piece
def jetty(g):                                           # timber jetty, runs out to +z (front) for 16 m
    for i in range(7):
        y = -1 - i * 2.4
        for s in (-1, 1): g.tube((s * 1.15, y, -4), (s * 1.15 + s * .04, y, .75 if i % 2 else .12), .13, "paint:woodd", 8); 
        g.box(-1.35, y - .09, -.32, 1.35, y + .09, -.12, "paint:woodd", .015)
    for s in (-1, 1): g.box(s * .95 - .08, -16, -.14, s * .95 + .08, 0, .0, "paint:woodd", .01)
    for i in range(64): y = -i * .25; a = g.rng.uniform(-.03, .03); g.quad(*[(x + a, yy, .05 + g.rng.uniform(0, .008)) for x, yy in ((-1.3, y - .24), (1.3, y - .24), (1.3, y), (-1.3, y))], "paint:planks", [(0, .02 + (i % 8) / 8), (1, .02 + (i % 8) / 8), (1, .115 + (i % 8) / 8), (0, .115 + (i % 8) / 8)]); g.box(-1.3 + a, y - .24, 0, 1.3 + a, y, .046, "paint:woodl", skip="tb" if i % 2 else "t")
    for s in (-1, 1):
        for i in (1, 3, 5): y = -1 - i * 2.4; g.path([(s * 1.17, y, .55), (s * 1.17, y - 1.2, .3), (s * 1.17, y - 2.4, .32), (s * 1.17, y - 3.6, .32), (s * 1.17, y - 4.8, .55)], .022, "paint:sand", 5) if i < 5 else None
@piece
def watchtower(g):                                      # broken round tower
    H = 9.5; n = 40; top = lambda t: H - 3.4 * max(0, math.cos(t - 2.2)) ** 1.5 - .7 * abs(noise.noise(V((math.sin(t) * 2.4, math.cos(t) * 2.4, 1)))) * 2 + .5 * ((int(t / (2 * pi) * n) * 7) % 3)
    wob = lambda r, t, z: r + .1 * noise.noise(V((math.sin(t) * 3, math.cos(t) * 3, z * .8)))
    ro = lambda z: 3.35 - .055 * z; th = .85; door_ = lambda i, z: i in (n - 1, 0) and z < 2.4
    for i in range(n):
        a, b = 2 * pi * (i - .5) / n, 2 * pi * (i + .5) / n; ha, hb = [top(round(2 * pi * (i + o) / n % (2 * pi), 5)) for o in (0, .999)]; h = top(2 * pi * i / n); zs = [-1.2, 0, 1.2, 2.4, 3.6, 4.8, 6, 7.2, 8.4, 9.6, 11]
        arrow = i in (10, 20, 30)
        for z0, z1 in zip(zs, zs[1:]):
            z1 = min(z1, h)
            if z1 <= z0: break
            if (i == 0) and 0 <= z0 < 2.4: continue
            q = lambda r, t, z: V((wob(r, t, z) * math.sin(t), -wob(r, t, z) * math.cos(t), z)); u = 21.6 / n
            if arrow and z0 == 4.8:
                m = (a + b) / 2; g.poly([q(ro(z0) - .05, a, z0), q(ro(z0) - .05, b, z0), q(ro(z1) - .05, b, z1), q(ro(z1) - .05, a, z1)], "paint:dark")
                for s, e in ((a, m - .02), (m + .02, b)): g.poly([q(ro(z0), s, z0), q(ro(z0), e, z0), q(ro(z1), e, z1), q(ro(z1), s, z1)], "rubble", [((i + (s - a) / (b - a)) * u, z0), ((i + (e - a) / (b - a)) * u, z0), ((i + (e - a) / (b - a)) * u, z1), ((i + (s - a) / (b - a)) * u, z1)])
            else: N_ = [V((math.sin(t), -math.cos(t), .05)) for t in (a, b, b, a)]; g.poly([q(ro(z0), a, z0), q(ro(z0), b, z0), q(ro(z1), b, z1), q(ro(z1), a, z1)], "rubble", [(i * u, z0), (i * u + u, z0), (i * u + u, z1), (i * u, z1)], N_)
            g.poly([q(ro(z0) - th, b, z0), q(ro(z0) - th, a, z0), q(ro(z1) - th, a, z1), q(ro(z1) - th, b, z1)], "rubble", [(-i * u - u, z0), (-i * u, z0), (-i * u, z1), (-i * u - u, z1)])
        g.poly([q(ro(h), a, h), q(ro(h), b, h), q(ro(h) - th, b, h), q(ro(h) - th, a, h)], "rubble"); h2 = top(2 * pi * ((i + 1) % n) / n); lo, hi = min(h, h2), max(h, h2)
        if hi - lo > .02: e = [q(ro(lo), b, lo), q(ro(lo) - th, b, lo), q(ro(hi) - th, b, hi), q(ro(hi), b, hi)]; g.poly(e if h2 < h else e[::-1], "rubble")
    # doorway arch and reveals
    with g.push(T(0, -3.36)):
        for s in (-1, 1): g.box(s * .42 - .16 if s < 0 else .26, -.06, -.3, -.26 if s < 0 else .42 + .16, .95, 1.75, "block", .03, skip="d")
        g.lathe([(0, 0)], 3, TR) if False else None; k = 7
        for i in range(k):
            t0, t1 = pi * i / k + .015, pi * (i + 1) / k - .015; f = lambda r, t, y: V((r * math.cos(t), y, 1.75 + r * math.sin(t))); r0, r1 = .27, .62
            for F, nm in (([f(r0, t0, -.07), f(r1, t0, -.07), f(r1, t1, -.07), f(r0, t1, -.07)], 0), ([f(r0, t1, -.07), f(r0, t1, .9), f(r0, t0, .9), f(r0, t0, -.07)], 0), ([f(r1, t0, -.07), f(r1, t0, .5), f(r1, t1, .5), f(r1, t1, -.07)], 0)): g.poly(F, "block")
    for i in range(12):                                 # corbels under the lost parapet
        t = 2 * pi * (i + .5) / 12
        if top(t) > 8.6:
            with g.push(R(t) @ T(0, -ro(8))): g.box(-.18, -.42, 7.75, .18, .1, 8.15, "block", .04, skip="b"); g.box(-.18, -.24, 7.45, .18, .1, 7.77, "block", .04, skip="b")
    for i in range(16): t = 2.2 + g.rng.gauss(0, .55); d = g.rng.uniform(3.6, 5.8); s = g.rng.uniform(.22, .5); g.push(T(d * math.sin(t), -d * math.cos(t), s * .3) @ R(g.rng.random() * 6) @ R(g.rng.uniform(-.4, .4), "X")); g.box(-s, -s * .7, -s * .5, s, s * .7, s * .5, "block", .06); g.m.pop()
    g.quad((-2.4, -2.4, .05), (2.4, -2.4, .05), (2.4, 2.4, .05), (-2.4, 2.4, .05), "cobble")
    for i in range(16): t = g.rng.random() * 6.28; g.clump((3.5 * math.sin(t), -3.5 * math.cos(t), .15), .35, .35, .25, 5, .55, "leaf:shrub")
@piece
def bridge(g):                                          # humpback bridge along x, 12 m, 6.4 m arch
    n = 28; L = 6.6; W = 1.5; R0 = 3.2; dk = lambda x: 3.5 - 2.4 * (abs(x) / L) ** 1.8; arch = lambda x: math.sqrt(max(0, R0 * R0 - x * x)) * .92 - .5 if abs(x) < R0 else -1.5; xs = sorted(set([-L + 2 * L * i / n for i in range(n + 1)] + [-R0, R0, -R0 + .02, R0 - .02, -3.05, 3.05]))
    for a, b in zip(xs, xs[1:]):
        za, zb = arch(a) if abs(a) < R0 else -1.5, arch(b) if abs(b) < R0 else -1.5; da, db = dk(a), dk(b)
        for s in (-1, 1):
            q = [(a, s * W, za), (b, s * W, zb), (b, s * W, db + .75), (a, s * W, da + .75)]; g.poly(q if s < 0 else q[::-1], "rubble", [(p[0], p[2]) for p in (q if s < 0 else q[::-1])])
            q = [(a, s * (W - .3), da), (b, s * (W - .3), db), (b, s * (W - .3), db + .75), (a, s * (W - .3), da + .75)]; g.poly(q[::-1] if s < 0 else q, "rubble", [(p[0], p[2]) for p in (q[::-1] if s < 0 else q)])
        g.quad((a, -W + .3, da), (b, -W + .3, db), (b, W - .3, db), (a, W - .3, da), "cobble")
        if abs(a) <= R0 and abs(b) <= R0: g.quad((b, -W, zb), (a, -W, za), (a, W, za), (b, W, zb), "block")
    for s in (-1, 1): g.quad((s * L, -s * W, -1.5), (s * L, s * W, -1.5), (s * L, s * W, dk(L)), (s * L, -s * W, dk(L)), "rubble")
    k = 26
    for i in range(k):                                  # coping stones follow the hump
        x = -L + 2 * L * (i + .5) / k; w = L / k - .012; t = math.atan2(dk(x + .1) - dk(x - .1), .2)
        for s in (-1, 1): g.push(T(x, s * (W - .15), dk(x) + .75) @ R(-t, "Y")); g.box(-w / math.cos(t), -.22, -.02, w / math.cos(t), .22, .14 + .02 * (i % 2), "block", .03, skip="d"); g.m.pop()
    k = 21
    for i in range(k):                                  # voussoirs
        t = pi * (i + .5) / k; f = lambda r, u, y: V((r * math.cos(u), y, r * math.sin(u) * .92 - .5)); h = pi / k / 2 - .006; r1 = R0 + .42 + (.08 if i == k // 2 else 0)
        if f(R0, t, 0).z < -.4: continue
        for s in (-1, 1): y = s * (W + .06); F = [f(R0, t - h, y), f(r1, t - h, y), f(r1, t + h, y), f(R0, t + h, y)]; g.poly(F if s < 0 else F[::-1], "block"); E = [f(r1, t - h, y), f(r1, t - h, s * W), f(r1, t + h, s * W), f(r1, t + h, y)]; g.poly(E if s < 0 else E[::-1], "block")
    for s in (-1, 1): 
        for x in (-L, L): g.box(x - .3, s * (W - .15) - .3, -1.0, x + .3, s * (W - .15) + .3, dk(L) + 1.1, "block", .05, skip="d"); g.box(x - .36, s * (W - .15) - .36, dk(L) + 1.1, x + .36, s * (W - .15) + .36, dk(L) + 1.25, "block", .04)
    for i in range(9): x = g.rng.choice((-1, 1)) * g.rng.uniform(3.4, 6.5); g.clump((x, g.rng.choice((-1, 1)) * (W + .15), .1), .4, .25, .3, 6, .6, "leaf:shrub")
def drystone(g, L, h=1.05, ends=(0, 0), seed=0):
    """Dry-stone wall along x, origin in the middle, individually shaped faces and upright cope stones."""
    n = round(L / .4); nz = 4; rr = lambda x, z, s: noise.noise(V((x * 1.9, z * 2.7, s * 5 + seed)))
    top = lambda x: h + .05 * math.sin(x * 2.1 + seed) * (1 if abs(x) < L / 2 - .1 else 0); wd = lambda z: .34 - .1 * z / h
    f = lambda i, j, s: V((-L / 2 + L * i / n, s * (wd(h * j / nz) + (.05 * rr(-L / 2 + L * i / n, h * j / nz, s) if 0 < i < n else 0)), top(-L / 2 + L * i / n) * j / nz if j else -.5))
    for i in range(n):
        g.quad(f(i, nz, -1), f(i + 1, nz, -1), f(i + 1, nz, 1), f(i, nz, 1), "rubble")
        for j in range(nz):
            for s in (-1, 1): q = [f(i, j, s), f(i + 1, j, s), f(i + 1, j + 1, s), f(i, j + 1, s)]; q = q if s < 0 else q[::-1]; g.poly(q, "rubble", [(p.x * s * -1 + seed, p.z) for p in q])
    for s in (-1, 1): i = 0 if s < 0 else n; q = [f(i, 0, -s), f(i, 0, s), f(i, nz, s), f(i, nz, -s)]; g.poly(q if s > 0 else q, "rubble", [(p.y, p.z) for p in q])
    x = -L / 2
    while x < L / 2 - .06:
        w = min(g.rng.uniform(.14, .3), L / 2 - x); hh = g.rng.uniform(.13, .24); xc = x + w / 2; g.push(T(xc, 0, top(xc) - .02) @ R(g.rng.uniform(-.1, .1), "Y") @ R(g.rng.uniform(-.06, .06))); g.box(-w / 2 + .006, -wd(h) - .03, 0, w / 2 - .006, wd(h) + .03, hh, "rubble", .035, skip="d"); g.m.pop(); x += w
@piece
def drywall_4m(g): drystone(g, 4.0)
@piece
def drywall_4m_b(g): drystone(g, 4.0, .95, seed=3)
@piece
def drywall_corner(g):
    with g.push(T(1.0, 0)): drystone(g, 2.0, seed=5)
    with g.push(T(0, 1.0) @ R(pi / 2)): drystone(g, 2.0, seed=6)
    g.box(-.4, -.4, -.5, .4, .4, 1.32, "block", .06, skip="d")
@piece
def drywall_gate(g):                                    # stone gateposts with a blue gate, 3 m opening half filled by the gate
    for s in (-1, 1): g.box(s * 1.75 - .3, -.3, -.5, s * 1.75 + .3, .3, 1.75, "block", .05, skip="d"); g.box(s * 1.75 - .38, -.38, 1.75, s * 1.75 + .38, .38, 1.9, "block", .04); g.push(T(s * 1.75, 0, 1.9)); g.lathe([(.16, 0), (.12, .06), (.24, .24), (.18, .42), (0, .5)], 12, "block", sharp=70); g.m.pop()
    for s in (-1, 1):
        for i in range(8): x = s * (.12 + i * .175); hh = 1.15 + .25 * (i / 7) ** 2; g.box(x - .045, -.025, .1, x + .045, .025, hh, "paint:blue", .01)
        for z in (.3, .95): g.box(min(s * .05, s * 1.42), .025, z, max(s * .05, s * 1.42), .065, z + .09, "paint:blue", .01)
@piece
def pergola(g):                                         # 8 by 3 m, vines and wisteria
    W, D, H = 4.0, 1.5, 2.6
    for x in (-3.8, -1.27, 1.27, 3.8):
        for y in (-D, D):
            with g.push(T(x, y)): g.box(-.27, -.27, -.3, .27, .27, .35, "block", .04, skip="d"); g.lathe([(.2, .35), (.19, 1.4), (.165, H - .22), (.21, H - .18), (.23, H - .08)], 14, C("white")); g.box(-.25, -.25, H - .1, .25, .25, H, TR, .03)
    for y in (-D, D): g.box(-W - .35, y - .08, H, W + .35, y + .08, H + .2, "paint:woodl", .02)
    for i in range(15): x = -W + 2 * W * i / 14; g.box(x - .05, -D - .5, H + .2, x + .05, D + .5, H + .34, "paint:woodl", .015)
    for y in (-1, 0, 1): g.box(-W - .2, y - .025, H + .34, W + .2, y + .025, H + .38, "paint:woodl")
    for x, y in ((-3.8, -D), (3.8, D), (1.27, -D), (-1.27, D)):
        P_ = [V((x + .26 * math.cos(t * 1.9), y + .26 * math.sin(t * 1.9), t * .52)) for t in range(6)]; g.path(P_ + [V((x, y, H + .3))], .035, "paint:woodd", 6)
        for p in P_[1:]: g.clump(p, .2, .2, .22, 5, .42, "leaf:vine")
    for i in range(110): x, y = g.rng.uniform(-W - .1, W + .1), g.rng.uniform(-D - .4, D + .4); g.clump((x, y, H + .47), .35, .35, .1, 3, .78, "leaf:" + ("vine", "vine", "wisteria", "bougain")[i % 4])
    for i in range(44): s = g.rng.choice((-1, 1)); x = g.rng.uniform(-W, W); y = s * (D + g.rng.uniform(-.3, .42)); g.card((x, y, H - .05 + g.rng.uniform(-.1, .15)), (g.rng.uniform(-.3, .3), s, 0), .8, "leaf:wisteria", 0, (x, 0, H + .3))
    g.quad((-W - .2, -D - .3, .02), (W + .2, -D - .3, .02), (W + .2, D + .3, .02), (-W - .2, D + .3, .02), "cobble")
    for x in (-2.5, 2.5): g.box(x - .8, .6, .42, x + .8, 1.05, .5, "paint:woodl", .02); g.box(x - .65, .68, 0, x - .45, .98, .42, "block", .02); g.box(x + .45, .68, 0, x + .65, .98, .42, "block", .02)
@piece
def aqueduct(g):                                        # 8 m bay, two tiers, tiles along x
    p = 8.0; D = 1.25
    def tier(z0, H, w, D, n, thick):
        o = [dict(x=p * (i + .5) / n, z=z0, w=w, h=H, kind="open", arch=1, trim="block", tw=.35, depth=2 * D, seg=14) for i in range(n)]
        with g.push(T(-p / 2, -D)): wall(g, p, z0, z0 + H + thick, o, "rubble")
        with g.push(T(p / 2, D) @ R(pi)): wall(g, p, z0, z0 + H + thick, [dict(q, depth=0.0) for q in o], "rubble")
    tier(0, 7.4, 5.4, 1.25, 1, 1.2); g.box(-p / 2, -1.45, -1.5, -2.6, 1.45, .5, "block", 0, skip="d"); g.box(2.6, -1.45, -1.5, p / 2, 1.45, .5, "block", 0, skip="d"); g.box(-p / 2, -1.45, 8.45, p / 2, 1.45, 8.75, "block")
    tier(8.75, 2.9, 1.9, .9, 3, .7); g.box(-p / 2, -1.08, 12.3, p / 2, 1.08, 12.6, "block"); g.box(-p / 2, -.85, 12.6, p / 2, -.5, 13.2, "rubble", 0, skip="d"); g.box(-p / 2, .5, 12.6, p / 2, .85, 13.2, "rubble", 0, skip="d")
    for s in (-1, 1):
        for y, a, b in ((1.25, 0, 8.5), (.9, 8.7, 12.35)): e = s * (p / 2 - .02); g.quad((e, -s * y, a), (e, s * y, a), (e, s * y, b), (e, -s * y, b), "rubble")
    for s in (-1, 1): g.box(s * 3.35 - .62 if s > 0 else -4, -1.4, 4.5, 4 if s > 0 else -2.73, 1.4, 4.75, "block", .04, skip="lr" if False else "")
@piece
def stairs_stone(g):                                    # 3 m rise, side walls with coping and pots
    with g.push(T(0, -2.7)): stairs(g, 2.2, 18, 3 / 18, .3)
    for s in (-1, 1):
        x = s * 1.28; q = [(x, -2.75, -1), (x, 2.7, -1), (x, 2.7, 3.75), (x, -2.75, .75)]
        for d in (-1, 1): r = [(p[0] + d * .16, p[1], p[2]) for p in q]; g.poly(r if d > 0 else r[::-1], C("white"), [(p[1] * d, p[2]) for p in (r if d > 0 else r[::-1])])
        g.quad((x - .16, -2.75, -1), (x + .16, -2.75, -1), (x + .16, -2.75, .75), (x - .16, -2.75, .75), C("white")); t = math.atan2(3.0, 5.45); g.push(T(x, -2.78, .74) @ R(t, "X")); g.box(-.22, 0, 0, .22, 6.24, .09, TR, .025); g.m.pop(); g.push(T(x, -2.95)); g.box(-.24, -.24, -1, .24, .24, 1.05, C("white"), .03, skip="d"); g.box(-.3, -.3, 1.05, .3, .3, 1.15, TR, .03); g.m.pop(); pot(g, x, -2.95, 1.15, .2, "geranium", .32, .3)
        g.quad((x + .16, 2.7, -1), (x - .16, 2.7, -1), (x - .16, 2.7, 3.75), (x + .16, 2.7, 3.75), C("white"))
    g.quad((1.12, 2.7, -1), (-1.12, 2.7, -1), (-1.12, 2.7, 3), (1.12, 2.7, 3), "block")
@piece
def laundry_line(g):
    for x in (-3, 3): g.tube((x, 0, -.3), (x, 0, 2.5), .045, "paint:woodd", 7); g.tube((x, -.4, 2.35), (x, .4, 2.35), .03, "paint:woodd", 6)
    laundry(g, (-3, -.35, 2.38), (3, -.35, 2.38), 0, 8); laundry(g, (-3, .35, 2.38), (3, .35, 2.38), 3, 7)
@piece
def plant_pots(g):
    pot(g, 0, 0, kind="lemon", r=.3, h=.55, plant=.6); pot(g, .75, .15, kind="geranium", r=.2, h=.36, plant=.32); pot(g, -.7, -.1, kind="cypress", r=.26, h=.5, plant=.6); pot(g, .35, -.5, kind="white", r=.17, h=.3, plant=.26)

# ---------- far clusters ----------
def tree_far(g, x, y, z, kind, s=1):
    if kind == "cypress": g.lathe([(.1, 0), (.75 * s, 1.0), (.85 * s, 2.5 * s), (.5 * s, 5.2 * s), (0, 7.4 * s)], 6, "paint:hedge", rfun=None, uvs=(0, .2, .45, .8, 1), sharp=90) if False else g.push(T(x, y, z)) and (g.lathe([(.1, 0), (.75 * s, 1.0), (.85 * s, 2.5 * s), (.5 * s, 5.2 * s), (0, 7.4 * s)], 6, "paint:hedge", uvs=(0, .2, .45, .8, 1), sharp=90), g.m.pop())
    elif kind == "pine": g.tube((x, y, z - .5), (x + .3, y, z + 4.2 * s), .22, "paint:woodd", 5, .14, caps=False); g.blob((x + .3, y, z + 5.0 * s), 2.7 * s, "paint:hedge", 1, .22, .42, x)
    else: g.blob((x, y, z + .7 * s), 1.2 * s, "paint:" + kind, 1, .25, .75, x + y)
def far_house(g, w, d, fl, col, sh, rk, rnd, flat=False, alone=False):
    fh = 3.0; n = max(1, round(w / 2.4)); xs = spread(w, n); f = []; dx = rnd.randrange(n)
    for k in range(fl):
        for i, x in enumerate(xs):
            if k == 0 and i == dx: f.append(dict(x=x, z=0, w=1.2, h=2.3, kind="door", arch=1, pane="paint:door_" + rnd.choice(("green", "blue", "oak", "red")), trim=TR)); continue
            if k and rnd.random() < .22: f.append(dict(x=x, z=k * fh + .15, w=1.1, h=2.2, kind="french", balc=rnd.random() < .5 and "geranium", bw=2.0, rail="stone" if rnd.random() < .6 else "iron", sh=sh)); continue
            f.append(dict(x=x, z=k * fh + 1.0, w=.95, h=1.4, sh=sh if rnd.random() < .85 else None, box="geranium" if rnd.random() < .18 else None))
    if rnd.random() < .22 and fl > 2: f = [o for o in f if o["z"] < (fl - 1) * fh] + [dict(x=x, z=(fl - 1) * fh + .3, w=1.55, h=2.2, kind="loggia", arch=1, depth=1.0) for x in xs]
    ns = max(1, round(d / 3.2)); sd = [dict(x=x, z=k * fh + 1.0, w=.9, h=1.35, sh=sh) for k in range(fl) for x in spread(d, ns) if rnd.random() < .8]
    back = [dict(x=x, z=k * fh + 1.0, w=.9, h=1.35, sh=sh) for k in range(fl) for x in xs[::2]] if alone else []
    volume(g, -w / 2, -d / 2, w / 2, d / 2, 0, fl * fh + .15, C(col), {"f": f, "l": sd, "r": [dict(o) for o in sd], "b": back}, None if flat else rk, found=7.0, skip="" if alone else "b", bands=(3.1,) if rnd.random() < .5 else (), oe=.4)
    if not flat and rnd.random() < .6: chimney(g, w * .22, d * .1, fl * fh + 1.2, .9, C(col))
def cluster(seed, rows, landmark, rise=.6):
    import random
    rnd = random.Random(seed); g = Geo(seed, far=True); cols = list(kit.COL)[:7] + ["rose", "cream"]; prev = None; count = 0; arc = lambda x: 5.5 * (x / 40) ** 2; shs = ["green", "blue", "brown", "sage", "teal", "wine", "white"]; y = 0
    for r, (n, xoff, yy) in enumerate(rows):
        z = yy * rise; x = xoff; items = []
        for i in range(n): w = rnd.choice((5.2, 6.2, 7.0, 7.8, 9.0)); items.append(w); 
        tot = sum(items) + (n - 1) * .5; x = xoff - tot / 2; xl, xr = x - 2, x + tot + 2
        # terrace: retaining wall with coping, paving, bushes
        k = 10; F = lambda t: yy - arc(t) - 7.2 + .9 * math.sin(t * .13 + r); X = [xl + (xr - xl) * i / k for i in range(k + 1)]
        for a, b in zip(X, X[1:]):
            g.quad((a, F(a), z - 6.5), (b, F(b), z - 6.5), (b, F(b), z), (a, F(a), z), "rubble", [(a, 0), (b, 0), (b, 6.5), (a, 6.5)]); g.quad((a, F(a), z), (b, F(b), z), (b, yy + 5 - arc(b), z), (a, yy + 5 - arc(a), z), "paint:sand"); g.quad((a, F(a) - .12, z - .1), (b, F(b) - .12, z - .1), (b, F(b) - .12, z + .8), (a, F(a) - .12, z + .8), C("white") if r % 2 else "stone"); g.quad((a, F(a) - .12, z + .8), (b, F(b) - .12, z + .8), (b, F(b) + .2, z + .8), (a, F(a) + .2, z + .8), TR)
        for w in items:
            d = rnd.uniform(6.2, 7.6); fl = rnd.choice((2, 2, 3, 3, 3, 4)); c = rnd.choice([c for c in cols if c != prev]); prev = c; count += 1
            with g.push(T(x + w / 2, yy - arc(x + w / 2) + rnd.uniform(-1.0, .8), z) @ R(-11 * (x + w / 2) / 1600 * .7 + rnd.uniform(-.05, .05))): far_house(g, w, d, fl, c, rnd.choice(shs), rnd.choice(("gx", "gx", "gy", "hip", "hip")), rnd, rnd.random() < .12)
            x += w + rnd.choice((0, .1, .5, 1.6))
            if rnd.random() < .45: tree_far(g, x - rnd.uniform(1, w), F(x) + rnd.uniform(.8, 1.6), z, rnd.choice(("bush", "bush_pink", "bush_red", "bush_pink")), rnd.uniform(.6, 1.1))
        if r: # stair up from the row below
            sx = rnd.uniform(xl + 4, xr - 4); zz = z - (yy - rows[r - 1][2]) * rise
            with g.push(T(sx, F(sx) - .1) @ R(pi / 2)): 
                nst = 10; hs = (z - zz) / nst
                for i in range(nst): g.box(-1.3, -3.2 + i * .55, z - 7, 0, -3.2 + (i + 1) * .55 + .01, zz + (i + 1) * hs, "stone", skip="dbr")
    t, g.tiny = g.tiny, False; landmark(g, rise); g.tiny = t
    # hillside skin: scrub and rock, falls away at the edges so it can sink into the terrain
    ex = [(min(xo - 34 for _, xo, _ in rows)), max(xo + 34 for _, xo, _ in rows)]; y1 = rows[-1][2] + 16; x0 = 8 * math.floor((ex[0] - 14) / 8); nx = math.ceil((ex[1] + 14 - x0) / 8); ny = math.ceil((y1 + 16) / 8); q = lambda i, j: (x0 + 8 * i, -16 + 8 * j)
    def hz(x, y): e = max(0, abs(x - (ex[0] + ex[1]) / 2) - (ex[1] - ex[0]) / 2 + 4); return rise * (y + arc(x) * .8) - 3.4 - .05 * e * e - .06 * max(0, y - y1 + 14) ** 2 + 2.4 * noise.noise(V((x * .11, y * .11, seed))) + (1.4 if e else 0) - 6 * max(0, (-y - 6) / 7)
    H = [[V((*q(i, j), hz(*q(i, j)))) for i in range(nx + 1)] for j in range(ny + 1)]
    for j in range(ny):
        for i in range(nx): c = [H[j][i], H[j][i + 1], H[j + 1][i + 1], H[j + 1][i]]; f = [(x0 + 8 * u, -16 + 8 * v) for u, v in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]; N_ = lambda x, y: V((hz(x - 2, y) - hz(x + 2, y), hz(x, y - 2) - hz(x, y + 2), 4)).normalized(); g.poly(c, "hill", f, [N_(*p) for p in f])
    def skin(x, y): u, v = (x - x0) / 8, (y + 16) / 8; i, j = min(max(int(u), 0), nx - 1), min(max(int(v), 0), ny - 1); u -= i; v -= j; return min(H[j][i].z * (1 - u) * (1 - v) + H[j][i + 1].z * u * (1 - v) + H[j + 1][i].z * (1 - u) * v + H[j + 1][i + 1].z * u * v, hz(x, y))
    for _ in range(46):
        x, y = rnd.uniform(ex[0] - 6, ex[1] + 6), rnd.uniform(-6, y1 - 2); r = min(range(len(rows)), key=lambda r: abs(rows[r][2] - y - 2)); n_, xo, _y = rows[r]
        if abs(x - xo) < n_ * 4.0 + 1.5: continue
        tree_far(g, x, y, skin(x, y) - .4, rnd.choice(("cypress", "cypress", "pine", "bush", "bush_pink", "bush")), rnd.uniform(.8, 1.3))
    return g, count
@piece
def village_a(g0):
    def lm(g, k):
        with g.push(T(3, 47, 47 * k - 1.0) @ S(1.0)): church(g)
    return cluster(11, [(8, 0, 0), (7, -5, 11), (7, 4, 22), (6, -3, 32.5), (3, -22, 43), (3, 25, 44)], lm)
@piece
def village_b(g0):
    def lm(g, k):
        with g.push(T(-9, 40, 40 * k - .5) @ S(.8)): # chapel with dome
            volume(g, -4, -5, 4, 5, 0, 7, C("white"), {"f": [dict(x=4, z=0, w=1.8, h=3.2, kind="door", arch=1, pane="paint:door_blue", trim=TR), dict(x=4, z=4.4, w=1.4, h=1.4, arch=1, pane="paint:rose", sill=False)]}, "gy", found=7)
            g.push(T(0, 7.5)); g.box(-4.2, -3, -7, 4.2, 5, 6, C("white"), skip="d"); g.lathe([(3.3, 6), (3.3, 8.2)], 12, C("white")); g.lathe([(3.5, 8), (3.6, 8.3), (3.3, 8.4)], 12, TR); dome(g, 3.3, 3.1, z=8.3); g.m.pop()
            g.push(T(6, -3)); volume(g, -1.5, -1.5, 1.5, 1.5, 0, 12, C("white"), {}, None, found=7, parapet=0); belfry(g, 2.8, 12, 15.4, C("white")); g.box(-1.6, -1.6, 15.3, 1.6, 1.6, 15.6, TR); roof(g, -1.4, -1.4, 1.4, 1.4, 15.6, "hip", .7, .15); g.m.pop()
    return cluster(29, [(5, 14, 0), (7, 4, 10.5), (7, -2, 21), (6, 3, 31.5), (3, 14, 41.5)], lm)

# Single houses, a wall and the church of the towns above, seen from 100 m and more. The game puts them up on its own hills.
HOUSES = [(8.4, 7.0, 2, "gx"), (6.4, 7.0, 2, "gx"), (10.5, 7.6, 2, "hip"), (7.4, 7.4, 3, "gy"), (9.6, 7.0, 2, "gx"), (6.8, 6.8, 3, "hip"), (11.5, 7.4, 3, "gx"), (5.6, 6.6, 2, "gy"), (8.2, 6.8, 3, "gx"), (9.0, 7.4, 3, "hip"), (7.2, 7.2, 2, None), (12.5, 6.8, 2, "gx")]
COLS = ["peach", "ochre", "rose", "lemon", "white", "cream", "cream", "sky", "terracotta", "white", "lemon", "rose"]
def houses():
    import random
    Geo.tiny = True
    cols = COLS; shs = ["green", "blue", "brown", "sage", "teal", "wine", "white"]
    for i, (w, d, fl, rk) in enumerate(HOUSES):
        g = Geo(300 + i, far=True); far_house(g, w, d, fl, cols[i], shs[i % 7], rk or "gx", random.Random(500 + i), rk is None, True); yield f"town_{i:02}", g
    g = Geo(330, far=True)
    g.box(-4, -.35, -5, 4, .35, 1.6, "rubble", skip="d"); g.box(-4.05, -.45, 1.6, 4.05, .45, 1.8, "stone"); yield "town_wall", g
    g = Geo(331, far=True); t, g.tiny = g.tiny, False; church(g); g.tiny = t; yield "town_church", g
    Geo.tiny = False
FAR = {"village_a", "village_b"}
LOD1 = {"clubhouse": "fine", "village_a": "tiny"}                  # own files, node lod1, for 150 m and beyond
def glassy(): return kit.material("lantern_glass", None, (.55, .75, .85, 1), rough=.05)
def lampy(): return kit.material("lantern_lamp", None, (1, .85, .5, 1), rough=.3, emit=(1, .75, .35, 1))
kit.CUSTOM.update({"glass": glassy, "lamp": lampy})

def main():
    names = [n for n in P if not ONLY or n in ONLY]; info = {}; col = os.path.join(os.path.dirname(os.path.abspath(__file__)), "colours.json")
    for n in names:
        clear(); setup(TEXD, col, "" if n in FAR else "_s"); g = Geo(sum(map(ord, n)))
        if n in FAR: g, cnt = P[n](g); polys = to_atlas(g.p); ob = mesh(n, polys, ao=5, rays=32, ground=False, ao_floor=.3); info[n] = {"houses": cnt}
        else: P[n](g); ob = mesh(n, g.p); info[n] = {}
        export(OUT + n + ".glb", [ob]); d = [round(v, 2) for v in ob.dimensions]; info[n].update(tris=tris(ob), size_kb=os.path.getsize(OUT + n + ".glb") // 1024, dims=[d[0], d[2], d[1]], materials=[m.name for m in ob.data.materials]); print("PIECE", n, json.dumps(info[n]), flush=True)
    for n, g in houses():
        if ONLY and n not in ONLY and "town" not in ONLY: continue
        clear(); setup(TEXD, col, ""); ob = mesh("lod1", to_atlas(seen(g.p)), ao=5, rays=32, ground=False, ao_floor=.3); export(OUT + n + ".glb", [ob]); print("PIECE", n, tris(ob), flush=True)
    for n, how in LOD1.items():
        f = n + "_lod1"
        if ONLY and f not in ONLY: continue
        clear(); setup(TEXD, col, "" if n in FAR else "_s"); setattr(Geo, how, True); g = Geo(sum(map(ord, n)), far=True)
        if n in FAR: g, _ = P[n](g); ob = mesh("lod1", to_atlas(seen(g.p)), ao=5, rays=32, ground=False, ao_floor=.3)
        else: P[n](g); ob = mesh("lod1", seen(g.p))
        setattr(Geo, how, False); export(OUT + f + ".glb", [ob]); print("PIECE", f, json.dumps({"tris": tris(ob), "materials": [m.name for m in ob.data.materials]}), flush=True)
    if not ONLY or "kit" in ONLY:                       # every near piece in one file so textures are shared
        clear(); setup(TEXD, col, "_s"); obs = []
        for n in P:
            if n in FAR: continue
            g = Geo(sum(map(ord, n))); P[n](g); obs.append(mesh(n, g.p))
        export(OUT + "village_kit.glb", obs); print("PIECE village_kit", json.dumps({"tris": sum(map(tris, obs)), "size_kb": os.path.getsize(OUT + "village_kit.glb") // 1024, "nodes": len(obs)}))
if __name__ == "__main__": main()
