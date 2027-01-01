# SPDX-License-Identifier: Apache-2.0
"""What the special effects for good shots sound like. Usage: wow.py <out dir>"""
import sys, subprocess
import numpy as np
import synth
from synth import *

OUT = sys.argv[1].rstrip("/") + "/"


def sweep(d, f0, f1, curve=1.0):
    """A tone that glides from one pitch to another."""
    u = t_(d) / d
    return np.sin(TAU * np.cumsum(f0 * (f1 / f0) ** (u ** curve)) / SR)


def formant(x, *bands): return sum(bp(x, f * .84, f * 1.19, 1) * g for f, g in bands)


def boing(d, f, g=1.0):
    """A ruler on the edge of a table."""
    t = t_(d); w = f * (1 + .35 * np.exp(-t * 5) * np.sin(TAU * (17 - 6 * t / d) * t))
    ph = TAU * np.cumsum(w) / SR
    return (np.sin(ph) + .5 * np.sin(2 * ph + 1) + .25 * np.sin(3 * ph)) * env(d, .003, 5) * g


def sparkle(d, n, lo=88, hi=108, g=.35):
    """Little bells that run up."""
    y = np.zeros((int((d + 1.2) * SR), 2)); scale = [k for k in range(lo, hi) if k % 12 in (0, 2, 4, 7, 9)]
    for i in range(n): u = i / n; add(y, pan(glock(scale[min(int(u * len(scale) + rng.integers(0, 3)), len(scale) - 1)], .1, .8), rng.uniform(-.8, .8)), u * d + rng.uniform(0, .02), g * (1 - .5 * u))
    return y


def bang(d=1.3, low=52, g=1.0):
    """A firework close by, more paper than powder."""
    y = np.zeros(int(d * SR)); add(y, thump(.7, 210, low, 22, 5), 0, 1); add(y, lp(noise(d), 1700) * np.exp(-t_(d) * 8), 0, 1.1); add(y, hp(noise(.08), 2400) * env(.08, .0003, 7), 0, .55)
    return np.tanh(y * 1.7) * g


def wow_pop():
    y = np.zeros((int(.9 * SR), 2)); add(y, st(sweep(.09, 380, 1500, .7) * env(.09, .002, 4)), 0, .8); add(y, st(noise(.02) * env(.02, .0003, 7)), .07, .4); add(y, sparkle(.16, 5, 86, 104, .45), .08)
    return fade(reverb(y, .12, .7, 6000), .0005, .3)


def wow_boom():
    y = np.zeros((int(1.9 * SR), 2)); add(y, st(bang(1.2, 50)), 0, .8); add(y, st(boing(.8, 155)), .05, .5); add(y, sparkle(.35, 9, 84, 106, .4), .12)
    return fade(outdoor(reverb(y, .16, 1.0, 4500), .1), .0005, .5)


def wow_super():
    """A rocket goes up, bursts, and brass laughs about it."""
    y = np.zeros((int(3.2 * SR), 2)); up = sweep(.42, 420, 2600, 1.3) * np.linspace(.2, 1, int(.42 * SR)) + .35 * bp(noise(.42), 1500, 6000) * np.linspace(0, 1, int(.42 * SR)) ** 2
    add(y, st(up), 0, .34); add(y, st(bang(1.5, 44)), .42, .95)
    for at, n in ((.5, 67), (.62, 71), (.74, 74), (.9, 79)): add(y, st(brass(n, .15 if n < 79 else .8)), at, .34)
    add(y, st(brass(83, .8)), .9, .22); add(y, st(brass(62, .8)), .9, .26); add(y, sparkle(.9, 22, 84, 110, .4), .5)
    return fade(reverb(y, .18, 1.3, 4500), .0005, .7)


def brass(n, d, v=1.0):
    f = midi(n); L = d + .18; t = t_(L); ph = TAU * np.cumsum(f * (1 - .05 * np.exp(-t * 30) + .006 * np.sin(TAU * 5.4 * t) * np.clip(t * 4 - .6, 0, 1))) / SR
    y = sum(np.sin(ph * k + .3 * k) / k ** .8 for k in range(1, 13)); open_ = np.minimum(t / .05, 1) * np.where(t < d, 1, np.exp(-(t - d) * 26))
    y = lp(y, 900, 1) * .6 + bp(y, 900, 3800, 1) * open_ ** 2; return fade(y / np.abs(y).max() * open_ * v, .002, .03)


def wow_mega():
    """Everything at once, and a siren whistle that cannot believe it."""
    y = np.zeros((int(5.6 * SR), 2)); add(y, st(sweep(.6, 300, 3000, 1.5) * np.linspace(.1, 1, int(.6 * SR))), 0, .3); add(y, st(bang(2.2, 36)), .6, 1.1)
    for i, at in enumerate((1.02, 1.38, 1.9, 2.5, 2.72, 3.3)): add(y, pan(bang(.9, 50 + 5 * i), rng.uniform(-.8, .8)), at, .42)
    for at, ns, d in ((.7, (67, 71, 74), .13), (.86, (67, 71, 74), .13), (1.02, (69, 72, 76), .13), (1.2, (71, 74, 79), .42), (1.68, (72, 76, 79), .13), (1.84, (74, 79, 83), 1.5)):
        for n in ns: add(y, pan(brass(n, d), (n - 75) / 14), at, .25)
        add(y, st(brass(ns[0] - 12, d)), at, .28)
    w = 1.3; t = t_(w); tone = np.sin(TAU * np.cumsum(900 + 700 * np.abs(np.sin(np.pi * 1.55 * t / w * 1.5))) / SR) * np.sin(np.pi * t / w) ** .5; add(y, pan(tone, .4), 2.2, .12)
    add(y, sparkle(2.4, 60, 80, 112, .36), .7); return fade(reverb(y, .2, 1.6, 4500), .0005, 1.0)


def wow_fountain():
    """Water under far too much pressure, full of bubbles."""
    d = 2.3; u = t_(d) / d; x = st(bp(noise(d), 500, 5200, 1)) * (np.minimum(u / .05, 1) * (1 - u) ** 1.2)[:, None] * .55
    for i in range(34): L = rng.uniform(.04, .09); f = rng.uniform(300, 900); add(x, pan(sweep(L, f, f * rng.uniform(1.7, 2.8)) * env(L, .004, 3), rng.uniform(-.8, .8)), rng.uniform(0, 1.0) ** 1.4 * 1.9, rng.uniform(.15, .5))
    return fade(reverb(x, .12, .8, 5000), .003, .5)


def quack(f, d):
    t = t_(d); u = t / d; ph = np.cumsum(f * (1.12 - .32 * u) * (1 + .02 * np.sin(TAU * 31 * t))) / SR; g = np.where((ph % 1) < .22, 1.0, -.28) + .12 * noise(d)
    y = formant(g, (820, 1.0), (1450, .95), (2750, .6)); return fade(y / np.abs(y).max() * np.minimum(t / .012, 1) * (1 - u) ** .6, .002, .02)


def wow_quack():
    y = np.zeros((int(2.0 * SR), 2))
    for at, f, d, p, g in ((0, 235, .17, -.5, 1), (.24, 262, .13, .3, .75), (.42, 221, .2, -.2, .9), (.72, 300, .1, .7, .6), (.85, 292, .1, .6, .6), (.98, 210, .3, 0, 1)): add(y, pan(quack(f, d), p), at, g)
    return fade(reverb(y, .1, .6, 5000), .001, .3)


def oink(f, d, snort):
    t = t_(d); u = t / d; rattle = .5 + .5 * np.sign(np.sin(TAU * 34 * t)) * np.exp(-u * 1.2)
    ph = np.cumsum(f * (1 + .9 * np.sin(np.pi * u) ** 2)) / SR; g = (np.where((ph % 1) < .3, 1.0, -.4)) * (1 - snort) + noise(d) * .6 * snort
    y = formant(g, (480, 1.0), (1150, .8), (2300, .5)) * (1 - snort * .8 * (1 - rattle)); return fade(y / np.abs(y).max() * np.minimum(t / .02, 1) * (1 - u) ** .5, .003, .03)


def wow_oink():
    y = np.zeros((int(2.6 * SR), 2))
    for at, f, d, s, p, g in ((0, 150, .16, .8, -.5, .9), (.17, 210, .24, .15, -.5, 1), (.62, 190, .14, .8, .5, .8), (.77, 290, .22, .1, .5, .9), (1.15, 130, .2, .9, 0, .9), (1.36, 240, .55, .1, 0, 1)): add(y, pan(oink(f, d, s), p), at, g)
    return fade(reverb(y, .12, .8, 4500), .001, .4)


def wow_saucer():
    """Something round that is not from here."""
    d = 2.8; t = t_(d); u = t / d; f = 430 * 2 ** (.55 * np.sin(TAU * (5.5 + 2 * u) * t) + .7 * u); ph = TAU * np.cumsum(f) / SR
    y = (np.sin(ph) + .3 * np.sin(2.01 * ph)) * np.sin(np.pi * u) ** .6; p = np.sin(TAU * .5 * t); return fade(reverb(np.stack([y * (1 - .5 * p), y * (1 + .5 * p)], 1) * .7, .3, 1.5, 5000), .01, .7)


def wow_screech():
    """A very large bird who knows it."""
    y = np.zeros((int(2.8 * SR), 2))
    for at, d, f, g in ((0, .75, 2500, 1), (.9, .28, 2750, .6), (1.22, .95, 2350, .9)):
        t = t_(d); u = t / d; ph = TAU * np.cumsum(f * (1 + .18 * np.sin(np.pi * np.minimum(u * 2.4, 1)) - .34 * u) * (1 + .02 * np.sin(TAU * 27 * t))) / SR
        v = (np.sin(ph) + .5 * np.sin(2 * ph) + .55 * np.sin(ph * .5)) * (.75 + .25 * np.sin(TAU * 62 * t)) + .3 * bp(noise(d), 1900, 5600); add(y, pan(v * np.minimum(t / .03, 1) * (1 - u) ** .7, .2), at, g * .6)
    return fade(outdoor(reverb(y, .3, 1.7, 5000), .25), .002, .7)


def wow_birds():
    """A whole family, and all of them talk at once."""
    y = np.zeros((int(2.3 * SR), 2))
    for i in range(26):
        L = rng.uniform(.05, .13); f = rng.uniform(2300, 4600); k = rng.uniform(.65, 1.6); at = i * .062 + rng.uniform(0, .05); p = rng.uniform(-.9, .9)
        for j in range(rng.integers(1, 4)): add(y, pan(sweep(L, f, f * k) * np.sin(np.pi * t_(L) / L), p), at + j * L * 1.25, rng.uniform(.25, .6))
    return fade(reverb(y, .14, .9, 7000), .001, .4)


def wow_fire():
    """Somebody lights the lawn."""
    d = 1.9; t = t_(d); u = t / d; y = np.zeros((len(t), 2)); add(y, st(bp(noise(d), 120, 900, 1) * np.minimum(u / .1, 1) * np.exp(-u * 3.2) * (1 + .4 * np.sin(TAU * 11 * t))), 0, 1.6); add(y, st(bp(noise(.5), 700, 4200) * np.sin(np.pi * t_(.5) / .5) ** 2), 0, .9)
    for _ in range(38): add(y, pan(hp(noise(.008), 1500) * env(.008, .0003, 5), rng.uniform(-.8, .8)), rng.uniform(.15, 1.7), rng.uniform(.15, .7))
    return fade(reverb(y, .08, .6, 5000), .002, .4)


for f in (wow_pop, wow_boom, wow_super, wow_mega, wow_fountain, wow_quack, wow_oink, wow_saucer, wow_screech, wow_birds, wow_fire):
    synth.rng = globals()["rng"] = np.random.default_rng(sum(map(ord, f.__name__))); x = st(f()); x = limit(trim(x - x.mean(0), -58), -1.5)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", str(SR), "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", OUT + f.__name__ + ".ogg"], input=x.astype(np.float32).tobytes(), check=True)
    print(f"{f.__name__:14} {len(x) / SR:.2f} s  rms {20 * np.log10(np.sqrt((x ** 2).mean())):.1f} dB")
