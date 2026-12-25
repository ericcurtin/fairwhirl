# SPDX-License-Identifier: Apache-2.0
"""Layered coastal limestone for tall cliffs, seamless."""
import numpy as np
from common import *


def ramp(e, w, p=0.6):
    return np.clip(e / w, 0, 1) ** p


def limestone(n=2048, M=14.0):
    """M metres per tile: wavy beds of uneven thickness, ledges, upright fractures, stains."""
    from ground import even, flat_n, hexc, mixn, out, ph, unit
    r = np.random.default_rng(77)
    px = n / M
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / px
    N = lambda beta, seed, lo=1, hi=1e9, an=(1, 1): (fnoise(n, beta, seed, lo, hi, an) - 0.5) / 0.18
    warp = 0.17 * N(3.5, 1, 1, 5, (0.9, 1.6)) + 0.018 * N(2.6, 2, 4, 40, (0.6, 1.2))
    th = np.array([0.9, 0.3, 1.5, 0.45, 0.22, 1.1, 0.6, 0.28, 1.9, 0.5, 0.8, 0.25, 0.4, 1.3, 0.35, 0.7, 1.0, 0.3])
    th = th * r.uniform(0.85, 1.15, len(th))
    th *= M / th.sum()
    top = np.concatenate([[0], np.cumsum(th)])
    k = len(th)
    yy = (y + warp) % M
    b = np.clip(np.searchsorted(top, yy, side="right") - 1, 0, k - 1)
    f = yy - top[b]
    e = np.minimum(f, th[b] - f)
    off = r.uniform(-1, 1, k)
    # each bed stands out by its own amount, changing along the face
    along = np.stack([N(3.2, 100 + i, 1, 12, (1, 0.3)) for i in range(4)])
    face = off[b] * 0.55 + np.choose(b % 4, along) * 0.45
    hard = np.clip(0.55 + 0.55 * N(2.6, 3, 1, 18), 0.08, 1.2)
    h = 0.24 * face * np.clip(th[b] / 0.8, 0.45, 1.2)
    h += 0.10 * (0.5 - np.sqrt(np.clip(f / th[b], 0, 1))) * hard  # proud top edge, undercut foot
    bedj = np.clip(ramp(e, 0.05 + 0.02 * N(2, 4, 2, 60).clip(-1, 1)) * hard + (1 - hard), 0, 1)
    h -= 0.07 * (1 - bedj)
    # fractures: short ones inside one or two beds, a few that run through many
    frac = np.ones((n, n), np.float32)
    step = np.zeros((n, n), np.float32)
    wob = 0.10 * N(2.8, 5, 1, 60, (1.3, 0.8)) + 0.02 * N(1.8, 6, 20, 300)
    for i in range(75):
        big = i < 4
        x0, b0 = r.uniform(0, M), r.integers(k)
        span = th[b0] * 0.5 + (r.uniform(1.8, 4.0) if big else r.uniform(0, 0.35))
        c0 = (top[b0] + top[b0 + 1]) / 2
        sy = (yy - c0 + M / 2) % M - M / 2
        dx = (x + wob * (1.6 if big else 1) + sy * r.normal(0, 0.10) - x0 + M / 2) % M - M / 2
        w = (0.036 if big else 0.024) * r.uniform(0.7, 1.4)
        fade = np.clip((span - np.abs(sy)) / 0.12, 0, 1)
        frac = np.minimum(frac, 1 - np.clip(1 - np.abs(dx) / w, 0, 1) ** 0.8 * fade * r.uniform(0.55, 1))
        step += np.where(dx > 0, np.exp(-dx / 0.9), 0) * fade * r.uniform(-0.07, 0.07)
    h += step - 0.08 * (1 - frac)
    lam = N(1.9, 7, 6, 500, (0.16, 1.0))
    pit = N(2.0, 8, 12, 400)
    s, g = ph("marble_cliff_04", n), ph("marble_cliff_05", n)
    sh = unit(s["h"])
    h += 0.012 * lam * hard + 0.012 * pit + 0.02 * (sh - blur(sh, 30))
    h = blur(h, 0.8).astype(np.float32)
    nn = mixn(mixn(normal_from_height(h, px * 0.62), flat_n(s["n"], 0.10)), flat_n(g["n"], 0.45))
    # colour: beds of cream, ochre and grey, scan detail, damp streaks, dark joints
    pal = np.array([hexc(c) for c in ("e2d2b4", "dcc69c", "d3c8b3", "e8dcc2", "d2b88c", "d9cdb6", "e0cfab", "c8bfae")])
    mix = np.clip(0.5 + 0.35 * N(2.8, 9, 1, 30, (0.6, 1.2)), 0, 1)[..., None]
    c = pal[r.integers(0, len(pal), k)][b] * 0.55 + (hexc("dcc8a2") * (1 - mix) + hexc("c9c1b1") * mix) * 0.45
    c = blur(c, 5)
    d1 = lum(s["c"]) / np.maximum(blur(lum(s["c"]), 28), 0.02)
    d2 = lum(g["c"]) / np.maximum(blur(lum(g["c"]), 60), 0.02)
    c = c * (np.clip(d1, 0.3, 1.8) ** 0.18 * np.clip(d2, 0.3, 1.8) ** 0.45)[..., None] * (1 + 0.05 * lam)[..., None]
    streak = np.clip(N(2.0, 10, 3, 300, (1.3, 0.22)) * 0.5 + N(2.6, 11, 1, 10) * 0.6 - 0.65, 0, 1)[..., None]
    c = c * (1 - streak * np.array([0.24, 0.25, 0.25]))
    rust = np.clip(N(2.4, 12, 2, 80, (0.7, 1.1)) * 0.7 - 0.5, 0, 1)[..., None]
    c = c * (1 - rust * np.array([0.02, 0.10, 0.24]))
    cav = np.clip((h - blur(h, 9)) / 0.05, -1, 1)
    gap = np.minimum(frac, 0.25 + 0.75 * bedj)
    c = c * (0.50 + 0.50 * gap)[..., None] * (1 + 0.20 * cav)[..., None]
    c = even(c.astype(np.float32), 420)
    c = c * (hexc("d9c7a2") / c.mean((0, 1)))
    # ledges catch light on top and shade the bed below
    c = c * (1 + 0.14 * np.clip((np.roll(blur(h, 3), -10, 0) - np.roll(blur(h, 3), 10, 0)) / 0.10, -1.6, 1))[..., None]
    ao = np.clip(0.86 + 0.30 * cav, 0.2, 1) * (0.55 + 0.45 * np.minimum(frac, bedj))
    rough = np.clip(0.86 + 0.06 * pit - 0.10 * streak[..., 0], 0.5, 1)
    out("rock", np.clip(c, 0, 1), nn, ao, rough, h, M, 88)
