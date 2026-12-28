# SPDX-License-Identifier: Apache-2.0
"""Makes every sound and tune. Usage: build.py <cc0 src dir> <out dir> [names...]"""
import sys, os, json
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from synth import *
import synth, music
SRC, OUT, ONLY = sys.argv[1].rstrip("/") + "/", sys.argv[2].rstrip("/") + "/", sys.argv[3:]
F = {}
def sound(gain=1.0, loop=False, peak=-1.5, rms=None, group="sfx"):
    def w(f): F[f.__name__] = (f, gain, loop, peak, rms, group); return f
    return w
def buf(d): return np.zeros(int(d * SR))
def src(n, a=0.0, d=None): return load(SRC + n, a, d)
def mono(x): return x.mean(1)
def norm(x): return x / np.abs(x).max()

# ---------- club hits ----------
def turf(d=.16, g=1.0, lo=250, hi=2600): return (bp(noise(d), lo, hi, 1) * np.minimum(t_(d) / .006, 1) * np.exp(-t_(d) * 30) + .7 * thump(d, 120, 62, 40, 7)) * g
def strike(fs, am, de, click=.5, body=(190, 90), bg=.6, d=.5, cf=(2500, 14000), ck=900):
    y = buf(d); add(y, modes(d, fs, am, de, .004)); add(y, bp(noise(.03), *cf, 1) * np.exp(-t_(.03) * ck) * click); add(y, thump(.14, *body, 45, 9) * bg); return y
def driver(pure):
    y = strike((1180, 2140, 3260, 4180, 5350, 6900), (.55, .42, .75, .50, .30, .16), (.05, .06, .12, .10, .08, .05) if not pure else (.06, .09, .22, .19, .14, .09), 1.1 if pure else .8, (230, 84), .85 if pure else .7); y = np.tanh(y * 1.5) / 1.2
    if pure: add(y, modes(.5, (3270, 6540), (.12, .05), (.45, .3)), .002)
    return outdoor(y, .20 if pure else .13)
def iron(pure):
    y = strike((840, 1730, 2910, 4350, 6100), (.40, .60, .45, .28, .12), (.05, .05, .08, .06, .04) if not pure else (.05, .06, .12, .10, .06), .9, (170, 70), .8); y = np.tanh(y * 1.4) / 1.15; add(y, turf(.17, .30 if pure else .48), .007); return outdoor(y, .14)
@sound()
def hit_driver_pure(): return driver(True)
@sound(.9)
def hit_driver(): return driver(False)
@sound(.95)
def hit_iron_pure(): return iron(True)
@sound(.88)
def hit_iron(): return iron(False)
@sound(.8)
def hit_wedge(): y = strike((690, 1390, 2450, 3700), (.45, .5, .25, .12), (.05, .05, .05, .035), .5, (150, 66), .7); add(y, turf(.22, .7, 300, 3800), .006); return outdoor(y, .10)
@sound(.6)
def hit_putt(): return reverb(strike((640, 1240, 2080, 3150), (.8, .45, .2, .08), (.055, .045, .035, .02), .16, (210, 130), .35, .3, (1500, 6000), 1300), .03, .3)
@sound(.9)
def hit_bad(): y = strike((410, 655, 1130, 1870, 2730), (.6, .55, .4, .25, .1), (.10, .08, .07, .05, .03), .5, (130, 60), 1.0); y *= 1 + .5 * np.sin(TAU * 74 * t_(.5)) * np.exp(-t_(.5) * 22); y = np.tanh(y * 1.8); add(y, turf(.2, .7, 180, 1700), .004); return outdoor(y, .06)
def wood(pure):
    y = strike((980, 1890, 2850, 3720, 4900), (.5, .5, .62, .34, .16), (.05, .06, .09, .07, .05) if not pure else (.06, .08, .16, .13, .09), .85, (200, 78), .8); y = np.tanh(y * 1.45) / 1.2; add(y, turf(.16, .22 if pure else .36), .006); return outdoor(y, .16)
@sound(.96)
def hit_wood_pure(): return wood(True)
@sound(.88)
def hit_wood(): return wood(False)
def grass(d, g): return bp(noise(d), 900, 7500, 1) * np.minimum(t_(d) / .012, 1) * np.exp(-t_(d) * 16) * (.45 + .55 * rng.random(int(d * SR)) ** 3) * g
def from_rough(fs, am, body, g): y = strike(fs, am, (.035, .035, .04, .03), .35, body, .85); y = lp(y, 5200, 1); add(y, turf(.24, .75, 200, 2400), .003); add(y, grass(.3, .75), .0); return outdoor(y, g)
def from_sand(fs, am, body):
    y = strike(fs, am, (.03, .03, .03, .02), .25, body, .75); y = lp(y, 3800, 1); d = .42; x = bp(noise(d), 700, 9500, 1) * np.minimum(t_(d) / .010, 1) * np.exp(-t_(d) * 11); add(y, x, .002, .75); add(y, x * rng.random(len(x)) ** 7 * 7, .05, .35); return outdoor(y, .05)
@sound(.85)
def hit_iron_rough(): return from_rough((780, 1600, 2700, 3900), (.4, .5, .3, .15), (150, 62), .08)
@sound(.8)
def hit_wedge_rough(): return from_rough((660, 1300, 2200, 3300), (.4, .4, .2, .1), (140, 60), .07)
@sound(.85)
def hit_wood_rough(): return from_rough((900, 1750, 2700, 3500), (.5, .5, .4, .2), (180, 72), .09)
@sound(.8)
def hit_iron_sand(): return from_sand((760, 1500, 2500, 3600), (.4, .4, .25, .1), (130, 56))
@sound(.8)
def hit_wedge_sand(): return from_sand((600, 1200, 2000, 3000), (.3, .3, .15, .06), (115, 50))
@sound(.9)
def hit_stone(): y = iron(False)[: int(1.0 * SR)]; add(y, strike((1650, 2630, 3920, 5600), (.7, .6, .4, .2), (.07, .06, .05, .04), 1.0, (420, 260), .4, .4), .003, .8); return y
@sound(.7)
def club_clatter():
    y = buf(1.4)
    for at, g, k in ((0, 1, 1), (.16, .6, 1.12), (.27, .45, .93), (.43, .3, 1.05), (.52, .18, 1.2)): add(y, modes(.4, np.array([520, 1370, 2210, 3480, 5100]) * k, (.5, .8, .6, .35, .2), (.12, .22, .16, .1, .06)) + turf(.4, .8), at, g)
    return outdoor(y, .06)
def whoosh(d, top, pk=.62):
    t = t_(d); u = t / d; x = noise(d); c = 250 + top * np.exp(-((u - pk) / .17) ** 2); y = np.zeros(len(t)); H = 1024; w = np.hanning(H * 2)
    for i in range(0, len(t) - 2 * H, H // 2): f = c[i + H]; y[i: i + 2 * H] += bp(x[i: i + 2 * H], f * .6, f * 1.6, 1) * w
    return st(norm(y)) * (np.exp(-((u - pk) / .20) ** 2) * fade(np.ones(len(t)), .02, .08))[:, None]
@sound(.5)
def swing_whoosh(): return whoosh(.55, 2300)
@sound(.4)
def swing_whoosh_soft(): return whoosh(.6, 1100)

# ---------- landings ----------
@sound(.7)
def land_turf(): y = buf(.35); add(y, thump(.2, 150, 62, 50, 8)); add(y, bp(noise(.18), 220, 1700, 1) * np.exp(-t_(.18) * 42) * .8); add(y, bp(noise(.12), 1500, 6000, 1) * np.exp(-t_(.12) * 60) * .16, .012); return reverb(y, .05, .4)
@sound(.45)
def bounce_turf(): y = buf(.25); add(y, thump(.13, 170, 80, 60, 9)); add(y, bp(noise(.1), 300, 2000, 1) * np.exp(-t_(.1) * 70) * .5); return y
@sound(.25, True, rms=-30)
def roll_green(): d = 2.0; n = int((d + .5) * SR); x = np.stack([bp(rng.standard_normal(n), 180, 1500, 1) for _ in (0, 1)], 1); w = 1 + .25 * np.sin(TAU * 9 * np.arange(n) / SR); return loop(x * w[:, None], .5)
@sound(.55)
def land_green(): y = buf(.3); add(y, thump(.16, 190, 88, 60, 9)); add(y, bp(noise(.1), 400, 2400, 1) * np.exp(-t_(.1) * 80) * .4); return reverb(y, .04, .4)
@sound(.75)
def land_sand():
    s = norm(trim(src("steps/Fantozzi-footsteps/ogg/Fantozzi-SandL1.ogg"))); y = np.zeros((int(.6 * SR), 2)); add(y, s, .0, .7); add(y, thump(.2, 105, 52, 40, 8), 0, .6); x = bp(noise(.5), 1200, 9000, 1) * np.exp(-t_(.5) * 9) * (rng.random(int(.5 * SR)) ** 6) * 6; add(y, x, .01, .35); return fade(y, .001, .1)
@sound(.8)
def land_stone(): y = strike((1650, 2630, 3920, 5600), (.7, .6, .4, .2), (.05, .05, .04, .03), .9, (420, 260), .5, .4); return outdoor(y, .22)
@sound(.7)
def leaves_rustle():
    y = np.zeros((int(1.2 * SR), 2))
    for i, (n, at, g) in enumerate((("03", 0, 1), ("11", .16, .8), ("07", .38, .6), ("15", .6, .35))): add(y, norm(trim(src(f"rustle/rustle/rustle{n}.flac")))[: int(.9 * SR)], at, g)
    return fade(y, .003, .3)
@sound(.85)
def trunk_knock(): y = np.zeros((int(.7 * SR), 2)); add(y, norm(trim(src("woodmetal/wood_hit_04.ogg")))[: int(.5 * SR)], 0, .45); add(y, modes(.4, (285, 512, 860, 1340, 2150), (1, .8, .5, .3, .15), (.14, .11, .08, .05, .03)), 0, .6); add(y, bp(noise(.02), 1500, 7000) * np.exp(-t_(.02) * 500), 0, .5); return outdoor(fade(y, .0005, .15), .14)
@sound(.6)
def referee_whistle():
    d = .46; t = t_(d); pea = .5 + .5 * np.sin(TAU * 34 * t + 1.4 * np.sin(TAU * 7 * t)); on = np.minimum(t / .012, 1) * np.minimum((d - t) / .035, 1).clip(0)
    bend = 1 - .05 * np.exp(-t * 60) - .03 * np.clip((t - d + .05) / .05, 0, 1)
    y = sum(a * np.sin(TAU * np.cumsum(f * bend * (1 + .012 * pea)) / SR) for f, a in ((2840, .6), (3130, .45), (5690, .07)))
    y = y * (.45 + .55 * pea) + .16 * bp(noise(d), 2200, 6500) * (.6 + .4 * pea); return outdoor(fade(y * on, .002, .03), .16)
@sound(.6)
def box_bell():
    y = np.zeros((int(1.5 * SR), 2)); hit = modes(.5, (1180, 1960, 2870, 3990, 5230), (1, .7, .5, .3, .16), (.34, .24, .16, .10, .06))
    for k in range(11): add(y, hit, .062 * k, .55 + .1 * (k % 2))
    add(y, modes(.8, (1180, 1960, 2870), (1, .6, .4), (.7, .45, .25)), .062 * 11, .6); return outdoor(fade(y, .001, .3), .14)
@sound(.8)
def pin_clank(): y = modes(1.0, (930, 1710, 2590, 4020, 5480, 7300), (.5, .9, .7, .45, .25, .12), (.30, .55, .42, .28, .16, .09)); y += .7 * modes(1.0, (934.5, 1717, 2602), (.5, .9, .7), (.3, .5, .4)); add(y, bp(noise(.02), 2500, 12000) * np.exp(-t_(.02) * 700), 0, .9); w = 1 + .25 * np.sin(TAU * 23 * t_(1.0)) * np.exp(-t_(1.0) * 6); return outdoor(y * w, .10)
@sound(.85)
def water_splash():
    y = np.zeros((int(1.7 * SR), 2)); a = norm(trim(src("splash_1.wav"))); b = norm(trim(src("water/splash_04.ogg"))); add(y, a[: int(1.5 * SR)], .012, .75); add(y, b[: int(1.2 * SR)], .0, .45); add(y, thump(.22, 230, 90, 26, 7), 0, .5)
    for k in range(9): f = rng.uniform(500, 1500); d = .05; add(y, pan(np.sin(TAU * np.cumsum(f * (1 + 6 * t_(d))) / SR) * np.exp(-t_(d) * 70), rng.uniform(-.6, .6)), .25 + .09 * k + rng.uniform(0, .05), .10)
    return fade(y, .001, .4)
@sound(.9)
def cup_drop():
    y = buf(.9); at, gap, g = 0, .115, 1.0
    for k in range(7): add(y, modes(.16, np.array([410, 905, 1480, 2260]) * (1 + .02 * k) * rng.uniform(.985, 1.015), (1, .7, .35, .15), (.10, .07, .04, .025)) + .15 * bp(noise(.16), 1500, 6000) * np.exp(-t_(.16) * 260), at, g); at += gap; gap *= .70; g *= .62
    add(y, thump(.12, 240, 150, 40, 8), 0, .4); return reverb(y, .16, .25, 2600)

# ---------- crowd: recorded applause plus many synthetic voices ----------
VOW = {"o": ((450, 60, 1), (820, 90, .55), (2600, 180, .10), (3300, 220, .05)), "aw": ((610, 70, 1), (930, 90, .6), (2550, 180, .10), (3300, 220, .05)), "a": ((760, 80, 1), (1250, 110, .65), (2600, 170, .22), (3500, 240, .1)), "e": ((540, 70, 1), (1850, 130, .5), (2600, 170, .3), (3500, 240, .1)), "u": ((330, 55, 1), (760, 90, .35), (2400, 180, .05), (3200, 220, .03))}
def voice(f0, vow, d, a=.05, rel=.25, breath=.12, vib=.01):
    """One person: a pitch curve through moving vowel resonances. f0 and vow are lists over the time."""
    n = int(d * SR); t = np.arange(n) / SR; u = t / d; f = np.interp(u, np.linspace(0, 1, len(f0)), f0) * (1 + vib * np.sin(TAU * rng.uniform(4.5, 6.2) * t + rng.uniform(0, 6)) + .006 * np.interp(t, np.arange(0, d + .1, .03), rng.standard_normal(len(np.arange(0, d + .1, .03))))); ph = np.cumsum(f) / SR + rng.random(); s = ph % 1; g = np.where(s < .62, .5 * (1 - np.cos(np.pi * s / .62)), np.maximum(0, np.cos((s - .62) / .38 * np.pi / 2)) if False else 1 - (s - .62) / .38 * (s < 1)); g = np.diff(g, prepend=g[0]); g = g / (np.abs(g).max() + 1e-9) + breath * rng.standard_normal(n) * (.3 + .7 * (s < .6)) * .25; y = np.zeros(n); sc = rng.uniform(.92, 1.14); m = len(vow)
    for k, v in enumerate(vow):
        w = np.clip(1 - np.abs(u * max(m - 1, 1) - k), 0, 1) if m > 1 else np.ones(n)
        for fc, bw, am in VOW[v]: b, aa = sg_res(fc * sc, bw * 1.4); y += lfil(b, aa, g) * am * w
    e = np.minimum(t / a, 1) * np.clip((d - t) / rel, 0, 1) ** 1.3; return y * e / (np.abs(y).max() + 1e-9)
def sg_res(f, bw): r = np.exp(-np.pi * bw / SR); return [1 - r], [1, -2 * r * np.cos(TAU * f / SR), r * r]
def lfil(b, a, x): return synth.sg.lfilter(b, a, x)
def people(n, d, fn, spread=.25, far=.5):
    y = np.zeros((int(d * SR), 2))
    for i in range(n):
        male = rng.random() < .55; b = rng.uniform(105, 175) if male else rng.uniform(195, 300); dist = rng.random(); x = fn(b, male); x = lp(x, 7000 - 4200 * dist * far, 1); add(y, pan(x, rng.uniform(-.95, .95)), abs(rng.normal(0, spread)), (1 - .65 * dist) * rng.uniform(.6, 1))
    return y
def claps(d, n, dens, peak=.3, rate=(3.0, 5.2)):
    """Single hands clapping, each person with an own pitch, rhythm and place."""
    y = np.zeros((int(d * SR), 2))
    for _ in range(n):
        f = rng.uniform(750, 1700); c = [bp(noise(.05), f * .6, f * 1.8, 1) * np.exp(-t_(.05) * rng.uniform(120, 220)) + .5 * hp(noise(.05), 2500, 1) * np.exp(-t_(.05) * 420) for _ in range(3)]; p, g, r = rng.uniform(-.95, .95), rng.uniform(.25, 1) ** 1.5, rng.uniform(*rate); at = abs(rng.normal(0, peak)); end = d - abs(rng.normal(0, d * dens)) - .1
        while at < end: add(y, pan(c[rng.integers(3)], p), at, g * rng.uniform(.7, 1) * min(1, (end - at) / .5 + .3)); at += 1 / r * rng.uniform(.88, 1.12)
    return y
def shape(d, a, h, r): return np.interp(t_(d), [0, a, h, d], [0, 1, .85, 0], left=0)[:, None] if r is None else (np.interp(t_(d), [0, a, h, d], [0, 1, .85, 0]) ** r)[:, None]
@sound(.55, rms=-20)
def applause_small(): d = 3.4; y = claps(d, 16, .28); a = norm(src("applause_2.wav", 1.2, d)); return reverb(y / y.std() * .1 + a[: len(y)] / a.std() * .035 * shape(d, .5, 1.8, 1.4), .12, .9, 3500)[: int(3.9 * SR)]
@sound(.8, rms=-17)
def applause_big():
    d = 6.5; a = src("applause_concert.ogg", 12, d); b = src("applause_hall.wav", 9, d); y = (norm(a) * .7 + np.roll(norm(b)[:, ::-1], 911, 0) * .6)[: int(d * SR)] * shape(d, .35, 3.6, 1.3); c = claps(d, 40, .25); v = people(16, d, lambda b, m: voice([b * 1.7, b * 2.3, b * 1.9], ["u", "u"] if rng.random() < .5 else ["e", "a"], rng.uniform(.5, 1.1), .06, .2), 1.0); return fade(y / y.std() * .1 + c / c.std() * .04 + lp(v, 5000) / v.std() * .018, .02, .6)
@sound(.85, rms=-16)
def cheer():
    d = 4.6
    def yell(b, m): k = rng.uniform(1.6, 2.3); L = rng.uniform(.9, 2.3); c = rng.random(); return voice([b * k * .8, b * k * 1.15, b * k * 1.1, b * k * .85], ["e", "a", "a"] if c < .55 else ["u", "u"] if c < .8 else ["a", "a"], L, .05, .5, .2)
    v = people(80, d, yell, .35); w = people(26, d, yell, 1.6); a = norm(src("applause_hall.wav", 5, d))[: int(d * SR)] * shape(d, .5, 2.8, 1.2); c = claps(d, 34, .22, .5); y = (v + w * .7); y = y / y.std() * .085 * shape(d, .16, 1.9, .8) + a / a.std() * .055 + c / c.std() * .03
    wh = np.zeros_like(y)
    for at, f in ((.7, 2300), (1.5, 2700)): t = t_(.55); x = np.sin(TAU * np.cumsum(f * (1 + .32 * np.sin(np.pi * np.clip(t / .5, 0, 1)) ** 2 * np.sign(.3 - t + .25))) / SR) * np.minimum(t / .03, 1) * np.clip((.55 - t) / .1, 0, 1); add(wh, pan(x, .5 if at < 1 else -.6), at, .018)
    return fade(reverb(y + wh, .16, 1.0, 3800)[: int(5.2 * SR)], .01, .7)
@sound(.7, rms=-20)
def gasp_ooh(): d = 2.4; v = people(64, d, lambda b, m: voice([b * 1.25, b * 1.75, b * 1.62, b * 1.2], ["u", "o", "o", "u"], rng.uniform(1.0, 1.6), .10, .6, .22), .13); i = people(22, d, lambda b, m: bp(noise(.32), 900, 5200, 1) * np.sin(np.pi * t_(.32) / .32) ** 2 * .3, .06); return fade(reverb(v / v.std() * .1 + i * .06, .16, .9, 3200), .01, .5)
@sound(.65, rms=-20)
def aww(): d = 2.7; v = people(60, d, lambda b, m: voice([b * 1.38, b * 1.5, b * 1.18, b * .98], ["aw", "aw", "o"], rng.uniform(1.3, 1.9), .14, .8, .16), .16); return fade(reverb(v, .16, .9, 3000), .01, .5)
@sound(.65, rms=-20)
def groan(): d = 2.6; v = people(58, d, lambda b, m: voice([b * 1.18, b * 1.22, b * .95, b * .80], ["o", "o", "u"], rng.uniform(1.2, 1.8), .10, .7, .20), .14); w = people(8, d, lambda b, m: voice([b * 1.5, b * 1.3, b], ["a", "o"], rng.uniform(.5, .8), .05, .3), .5); return fade(reverb(v / v.std() * .1 + w / w.std() * .03, .16, .9, 2600), .01, .5)
@sound(.35, True, rms=-27, group="ambience")
def crowd_murmur():
    d = 24.0; n = int((d + 3) * SR); y = np.zeros((n, 2)); a = src("crowd_talk.ogg"); a = a / a.std()
    for k, r in enumerate((.86, .93, 1.0, 1.08, 1.15, .90, 1.04)): x = speed(a, r); x = np.concatenate([x, x[::-1] * 0 + np.roll(x, 7777, 0)]); o = int(rng.uniform(0, len(x) - n)); z = x[o: o + n]; y += (z if k % 2 else z[:, ::-1]) * (.8 if k < 5 else .5)
    y = lp(hp(y, 160), 2300, 1); e = np.sqrt(np.convolve((y ** 2).mean(1), np.ones(8820) / 8820, "same")); y = y / (e[:, None] / e.mean()) ** .75; return loop(reverb(y, .2, .8, 2200)[:n], 3.0)

# ---------- ambience ----------
@sound(.5, True, rms=-25, group="ambience")
def amb_sea():
    d = 48.0; n = int((d + 4) * SR); y = np.zeros((n, 2)); w = [norm(src(f"wave_{k}.flac")) for k in (1, 2, 3, 4)]; at = 0.0
    while at < d + 2: x = speed(w[rng.integers(4)], rng.uniform(.55, .85)); x = fade(x, .5 * len(x) / SR * .5, .5 * len(x) / SR); add(y, x if rng.random() < .5 else x[:, ::-1], at, rng.uniform(.5, 1)); at += rng.uniform(1.4, 3.4)
    t = np.arange(n) / SR; sw = .55 + .45 * np.sin(TAU * t / 8.0 + 1.0 * np.sin(TAU * t / 24)); b = np.stack([lp(rng.standard_normal(n), 650, 1), lp(rng.standard_normal(n), 650, 1)], 1); h = np.stack([bp(rng.standard_normal(n), 900, 5000, 1) for _ in (0, 1)], 1); y = y * .6 + b / b.std() * .05 * sw[:, None] + h / h.std() * .022 * (np.roll(sw, -int(1.2 * SR)) ** 3)[:, None]
    for at, k, p, g in ((3.5, 1, -.6, .30), (12.0, 2, .5, .24), (19.4, 3, .2, .22), (26.0, 1, .7, .16), (34.5, 5, -.4, .22), (41.0, 7, -.1, .2), (43.2, 2, -.7, .18)): x = hp(mono(src(f"gull_{k}.wav")), 700); add(y, reverb(pan(fade(norm(x), .05, .2), p), .5, 1.6, 3000), at, g * .55)
    return loop(y, 4.0)
@sound(.45, True, rms=-28, group="ambience")
def amb_breeze():
    d = 48.0; n = int((d + 4) * SR); w = src("park_wind.wav", 60, d + 4)[:n]; b = src("park_birds.wav", 95, d + 4)[:n]; y = hp(w, 120) / hp(w, 120).std() * .05 + hp(b, 500) / hp(b, 500).std() * .03; t = np.arange(n) / SR; g = np.stack([bp(rng.standard_normal(n), 250, 1500, 1) for _ in (0, 1)], 1); y += g / g.std() * .018 * (.5 + .5 * np.sin(TAU * t / 12 + np.sin(TAU * t / 48)))[:, None]
    c = hp(src("cicada_2.ogg", 3, 28), 2500); c = np.concatenate([c, c[::-1]])[:n]; c2 = hp(src("cicada_3.wav", 20, 40), 2500); c2 = np.concatenate([c2, c2[::-1]])[:n]; y += c / c.std() * .010 + c2[:, ::-1] / c2.std() * .008 * np.array([.4, 1.2])
    k = hp(src("birds.ogg", 0, 30), 1200); add(y, reverb(k * np.array([1.1, .5]), .5, 1.5, 3500), 6, .10 / k.std() * .10); add(y, reverb(k[:, ::-1] * np.array([.5, 1.0]), .6, 1.8, 3000), 30 - 8, .05 / k.std() * .10); return loop(y, 4.0)

@sound(.4, True, rms=-29, group="ambience")
def amb_wind(): d = 32.0; n = int((d + 4) * SR); w = hp(src("park_wind.wav", 120, d + 4)[:n], 90); t = np.arange(n) / SR; g = np.stack([bp(rng.standard_normal(n), 180, 900, 1) for _ in (0, 1)], 1) * (.45 + .4 * np.sin(TAU * t / 8 + .8 * np.sin(TAU * t / 16)))[:, None] + .35 * np.stack([bp(rng.standard_normal(n), 1200, 4500, 1) for _ in (0, 1)], 1) * (np.clip(np.sin(TAU * t / 16 + 1), 0, 1) ** 2)[:, None]; return loop(w / w.std() * .05 + g / g.std() * .04, 4.0)
@sound(.4, True, rms=-30, group="ambience")
def amb_birds():
    d = 40.0; n = int((d + 4) * SR); b = hp(src("park_birds.wav", 200, d + 4)[:n], 900); y = b / b.std() * .03; k = hp(src("birds.ogg", 0, 30), 1200); k = k / k.std()
    for at, c, g in ((1, (1.1, .4), .022), (14, (.4, 1.1), .012)): add(y, reverb(k * np.array(c), .6, 1.8, 3500), at, g)
    return loop(y[:n], 4.0)

# ---------- interface ----------
def tones(seq, ins=marimba, d=.3, tail=.6, g=.8, wet=.12):
    y = np.zeros((int((max(a for a, *_ in seq) + 1.3 + tail) * SR), 2))
    for a, n, *v in seq: add(y, st(ins(n, d, v[0] if v else .8)), a, g)
    y = reverb(y, wet, .7, 5000); return fade(trim(y, -50), .0005, .06)
@sound(.45, group="ui")
def ui_move(): return tones([(0, 79, .5)], d=.05)
@sound(.55, group="ui")
def ui_select(): return tones([(0, 74, .7), (.055, 81, .8)])
@sound(.5, group="ui")
def ui_back(): return tones([(0, 76, .7), (.055, 69, .7)])
@sound(.5, group="ui")
def ui_toggle(): y = tones([(0, 83, .6)], d=.05); add(y, rim(.5), 0, .5); return y
@sound(.6, group="ui")
def ui_tick(): return tones([(0, 86, .6)], glock, .1)[: int(.35 * SR)] * np.linspace(1, 0, int(.35 * SR))[:, None] ** 1.5
@sound(.65, group="ui")
def ui_go(): return tones([(0, 86, .8), (0, 93, .6), (0, 98, .4)], glock, .4)
@sound(.35, group="ui")
def xp_tick(): return tones([(0, 91, .5)], marimba, .05)[: int(.16 * SR)] * np.linspace(1, 0, int(.16 * SR))[:, None]
@sound(.7, group="ui")
def ring_closed(): return tones([(0, 74), (.09, 78), (.18, 81), (.27, 86), (.27, 90, .5)], vibes, .5, 1.0, .7, .25)
@sound(.8, group="ui")
def level_up(): y = tones([(0, 67), (.10, 71), (.20, 74), (.30, 79), (.42, 83), (.42, 86), (.42, 79)], vibes, .8, 1.2, .55, .25); add(y, tones([(.42, 91, .6), (.52, 95, .5), (.62, 98, .5)], glock, .4), 0, .35); add(y, st(kick(.7)), .42, .7); return y
@sound(.8, group="ui")
def achievement(): y = tones([(0, 74), (0, 78), (.14, 79), (.14, 83), (.30, 81), (.30, 86), (.30, 90)], vibes, .9, 1.4, .5, .3); add(y, tones([(.30 + .06 * k, n, .5) for k, n in enumerate((86, 90, 93, 98, 102))], glock, .3), 0, .3); return y
@sound(.8, group="ui")
def record(): y = tones([(.0, 71), (.12, 71), (.24, 74), (.36, 79), (.52, 78), (.68, 79), (.68, 83), (.68, 86)], marimba, .4, 1.2, .6, .25); add(y, tones([(.68, 79), (.68, 83), (.68, 91)], vibes, 1.0, 1.4), 0, .5); [add(y, shaker(.8, .12), .68 + .07 * k, .5) for k in range(4)]; return y
@sound(.3, group="ui")
def power_tick(): return fade(st(modes(.05, (1900, 3300), (1, .3), (.02, .012)) + .2 * rim(.4)[: int(.05 * SR)]), .0003, .01)
@sound(.7, group="ui")
def perfect_strike():
    y = np.zeros((int(1.5 * SR), 2))
    for k, n in enumerate((86, 93, 98, 102, 105, 110)): add(y, pan(glock(n, .4, .7), (-1) ** k * .15 * k), .028 * k, .5 * .86 ** k)
    x = hp(noise(.7), 7000) * np.exp(-t_(.7) * 6) * np.minimum(t_(.7) / .03, 1) * (.5 + .5 * np.sin(TAU * 31 * t_(.7))); add(y, x, .02, .05); add(y, thump(.3, 160, 70, 22, 6), 0, .35); return fade(reverb(y, .25, 1.2, 6000), .0005, .4)

# ---------- music ----------
for n, g in (("music_title", .7), ("music_play", .42), ("music_menu", .55), ("music_tense", .5), ("music_result", .55)): F[n] = (getattr(music, n), g, True, -1.5, {"music_title": -18, "music_play": -22, "music_menu": -20, "music_tense": -20, "music_result": -20}[n], "music")
for n in ("sting_birdie", "sting_eagle", "sting_par", "sting_bogey", "sting_win"): F[n] = (getattr(music, n), .8, False, -1.5, None, "music")

os.makedirs(OUT, exist_ok=True); info = {}
if ONLY and os.path.exists(OUT + "sound.json"): info = json.load(open(OUT + "sound.json"))["sounds"]
for n, (f, g, lo, pk, rms, grp) in F.items():
    if ONLY and n not in ONLY: continue
    synth.rng = music.rng = globals()["rng"] = np.random.default_rng(sum(map(ord, n)))
    x = st(f()); x = x - x.mean(0); x = limit(x, pk, rms); x = x if lo else trim(x, -62) if grp != "ui" else x; save(x, OUT + n + ".ogg", 5 if grp != "music" else 6)
    info[n] = {"file": n + ".ogg", "seconds": round(len(x) / SR, 3), "samples": len(x), "loop": lo, **({"loop_start": 0, "loop_end": len(x)} if lo else {}), "gain": g, "group": grp}; print(n, info[n]["seconds"], "peak %.2f rms %.1f dB" % (np.abs(x).max(), 20 * np.log10(np.sqrt((x ** 2).mean()))), flush=True)
json.dump({"rate": SR, "sounds": dict(sorted(info.items()))}, open(OUT + "sound.json", "w"), indent=1)
