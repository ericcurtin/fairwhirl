# SPDX-License-Identifier: Apache-2.0
"""Sounds that belong to the ferry captain, the clock repairer's apprentice and the baritone. Usage: golfers_b.py <out dir>"""
import sys, subprocess
import numpy as np
import synth
from synth import *

OUT = sys.argv[1].rstrip("/") + "/"


def ship_horn():
    """Two low pipes and a lot of air."""
    d = 1.15; t = t_(d); y = np.zeros(len(t)); bend = 1 - .05 * np.exp(-t * 16)
    for f, g in ((116.5, 1.0), (146.8, .75), (233.5, .22)):
        ph = TAU * np.cumsum(f * bend * (1 + .0015 * np.sin(TAU * 5.1 * t))) / SR
        y += g * sum(np.sin(ph * k + k) * a for k, a in enumerate((1, .75, .62, .40, .30, .18, .12, .07), 1))
    e = np.minimum(t / .06, 1) * np.minimum((d - t) / .16, 1); y = lp(y, 1500) + .25 * bp(noise(d), 300, 1800) * .4
    return fade(outdoor(reverb(y * e, .28, 1.6, 2200), .16), .002, .5)


def clock_tick():
    y = np.zeros(int(.16 * SR)); add(y, modes(.06, (2350, 3900, 6100), (1, .55, .3), (.030, .020, .012)), 0, 1); add(y, modes(.12, (410, 760), (.8, .4), (.07, .04)), .002, .7); add(y, hp(noise(.01), 3000) * env(.01, .0002, 6), 0, .25)
    return fade(st(y), .0003, .03)


def clock_wind():
    """A ratchet, turned eight times."""
    y = np.zeros(int(1.3 * SR))
    for i in range(27): k = i // 5; add(y, modes(.03, (1700 + 40 * (i % 5), 3300, 5200), (1, .6, .3), (.018, .012, .008)), .235 * k + .028 * (i % 5) + rng.uniform(0, .003), .5 + .1 * (i % 5))
    return fade(st(y), .0003, .05)


def clock_alarm():
    """Two small bells and one hammer that cannot stop."""
    y = np.zeros((int(1.9 * SR), 2))
    for i in range(33):
        f = 2090 if i % 2 else 2480; add(y, pan(modes(.5, (f, f * 2.41, f * 3.9, f * 5.2), (1, .5, .28, .15), (.42, .22, .12, .06), .001), -.25 if i % 2 else .25), i * .0345, .55)
    return fade(reverb(y, .12, .8, 6000), .0005, .35)


def ship_bell():
    y = np.zeros((int(2.4 * SR), 2)); f = 988
    for at, g in ((0, 1), (.27, .85)): add(y, st(modes(2.0, (f * .5, f, f * 1.19, f * 1.5, f * 2.01, f * 2.74, f * 3.76), (.35, 1, .5, .3, .45, .25, .15), (1.7, 1.8, 1.3, 1.0, .8, .45, .25), .0006)), at, g)
    return fade(reverb(y, .16, 1.4, 5000), .0004, .7)


def voice(f0, d, late=.35):
    """One open vowel from a large chest: a buzzing source, five formants, and vibrato that comes in late."""
    t = t_(d); vib = smoothstep((t - late) / .5); f = f0 * 2 ** ((-1.6 * np.exp(-t * 14) + .42 * vib * np.sin(TAU * 5.4 * t) + .05 * lp(noise(d), 3) * 20) / 12)
    ph = np.cumsum(f) / SR; n = int(9000 / f0); y = sum(np.sin(TAU * ph * k) * k ** -1.15 for k in range(1, n)); y += .02 * noise(d)
    out = sum(g * bp(y, c - w, c + w, 1) for c, w, g in ((620, 60, 1.0), (1060, 70, .62), (2550, 110, .34), (2900, 120, .36), (3350, 150, .20))) + .10 * lp(y, 500)
    swell = np.minimum(t / .09, 1) * np.minimum((d - t) / .12, 1) * (.72 + .28 * np.sin(np.pi * np.clip(t / d, 0, 1)))
    return out * swell


def smoothstep(x): x = np.clip(x, 0, 1); return x * x * (3 - 2 * x)


def aria_note():
    y = voice(293.7, 1.65); return fade(reverb(np.r_[y, np.zeros(int(.9 * SR))], .30, 1.9, 4500), .003, .5)


def aria_long():
    """Up a step in the middle, because he can."""
    a, b = voice(293.7, 1.0, .5), voice(392.0, 1.75, .25); y = np.zeros(int(3.7 * SR)); add(y, a, 0, 1); add(y, b, .93, 1.0); return fade(reverb(y, .32, 2.2, 4500), .003, .6)


for f in (ship_horn, clock_tick, clock_wind, clock_alarm, ship_bell, aria_note, aria_long):
    synth.rng = globals()["rng"] = np.random.default_rng(sum(map(ord, f.__name__))); x = st(f()); x = limit(trim(x - x.mean(0), -58), -1.5)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", str(SR), "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", OUT + f.__name__ + ".ogg"], input=x.astype(np.float32).tobytes(), check=True); print(f.__name__, len(x) / SR)
