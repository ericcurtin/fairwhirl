# SPDX-License-Identifier: Apache-2.0
"""Tunes written for this game. Notes are (beat, length, midi, velocity)."""
import numpy as np
import synth
from synth import *
rng = synth.rng
# chord name: (bass, voicing for the guitar)
CH = {"G": (43, (55, 59, 62, 66, 69)), "Em": (40, (55, 59, 62, 64, 67)), "Am": (45, (57, 60, 64, 67, 71)), "D": (38, (54, 60, 62, 64, 69)), "Ds": (38, (55, 57, 60, 64, 69)), "B7": (47, (57, 59, 63, 66, 69)), "C": (48, (55, 59, 64, 67, 71)), "Cm": (48, (55, 57, 60, 63, 67)), "Bm": (47, (57, 59, 62, 66, 69)), "E7": (40, (56, 59, 62, 64, 68)), "F": (41, (57, 60, 64, 67, 72)), "G6": (43, (55, 59, 62, 64, 71)), "A7": (45, (55, 57, 61, 64, 69)), "Dm": (50, (57, 60, 62, 65, 69)), "Gm": (43, (58, 62, 65, 67, 70)), "Bb": (46, (57, 58, 62, 65, 69)), "Cadd": (48, (55, 60, 62, 64, 67))}
def shift(m, at, tr=0): return [(b + at, d, n + tr, *v) for b, d, n, *v in m]

def bossa(s, prog, g=1.0, at=0, per=4, light=False):
    """Thumb and fingers comping with small spread chords."""
    for i, c in enumerate(prog):
        bs, v = CH[c]; b = at + i * per; pat = ((0, 1.0), (1.5, .8), (3, .9)) if i % 2 == 0 else ((.5, .8), (1.5, .75), (2.5, .85)); pat = pat[::2] if light else pat
        for q, vel in pat:
            for k, n in enumerate(v[1:]): s.play(guitar, [(b + q + k * .012, 1.0 if q != 3 else .9, n, .62 * vel)], .30 * g, -.28 + .06 * k, .25, hum=.003)
        s.play(guitar, [(b, 1.8, bs + (12 if bs < 40 else 0), .75), (b + 2, 1.8, (bs + 7 if bs + 7 < 52 else bs - 5) + (12 if bs < 38 else 0), .65)], .34 * g, -.15, .2, hum=.004)
def arps(s, prog, g=1.0, at=0, per=4, order=(0, 2, 3, 1, 4, 2, 3, 1), p=-.25, step=.5):
    for i, c in enumerate(prog):
        bs, v = CH[c]; s.play(guitar, [(at + i * per, per * .9, bs if bs >= 40 else bs + 12, .7)], .36 * g, p, .25)
        for k in range(int(per / step)): s.play(guitar, [(at + i * per + k * step, 1.4, v[order[k % len(order)]], .52 + .12 * (k % 4 == 0) + .05 * (k % 3 == 0))], .32 * g, p + .03 * (k % 3), .3, hum=.006)
def bassline(s, prog, g=1.0, at=0, per=4, busy=True):
    for i, c in enumerate(prog):
        r = CH[c][0]; r = r if r <= 45 else r - 12; f = r + 7 if r + 7 <= 47 else r - 5; nx = CH[prog[(i + 1) % len(prog)]][0]; nx = nx if nx <= 45 else nx - 12; b = at + i * per; line = [(b, 1.4, r, .9), (b + 1.5, .45, r, .55), (b + 2, 1.35, f, .8), (b + 3.5, .45, nx + (1 if nx < r else -1), .6)] if busy else [(b, 1.8, r, .8), (b + 2.5, 1.2, f, .6)]
        s.play(bass, line, .52 * g, 0, .05, hum=.004, legato=.9)
def groove(s, bars, at=0, g=1.0, full=True, per=4):
    for i in range(bars):
        b = at + i * per
        for k in range(per * 2): s.put(shaker(.45 + .3 * (k % 2)), b + k * .5 + .01, .30 * g, .45, .1)
        for k in range(per * 4):
            if k % 2: s.put(shaker(.20, .06), b + k * .25, .22 * g, .45, .1)
        if not full: continue
        s.put(kick(.6), b, .50 * g, 0, .02); s.put(kick(.45), b + 1.5, .36 * g, 0, .02); s.put(kick(.5), b + 2, .40 * g, 0, .02)
        for q in ((0, 1.5, 3) if i % 2 == 0 else (1, 2.5)): s.put(rim(.5), b + q, .26 * g, -.4, .3)
        for q in (1, 3): s.put(brush(.5), b + q, .5 * g, .15, .15)
        for q, n, v in (((3, 58, .5), (3.5, 58, .6), (1.75, 52, .35)) if i % 2 else ((2.5, 58, .4), (3.5, 52, .5))): s.put(conga(n, v), b + q, .24 * g, .5, .25)
def pads(s, prog, g=1.0, at=0, per=4):
    for i, c in enumerate(prog):
        for k, n in enumerate(CH[c][1][1:4]): s.play(padv, [(at + i * per, per, n, .7)], .115 * g, (-.6, 0, .6)[k], .5, hum=0)

# title theme, G major
A = [(0, 1.4, 74), (1.5, .45, 71, .65), (2, .95, 74), (3, .95, 76), (4, 1.9, 79, .9), (6.5, .45, 78, .7), (7, .95, 76), (8, 1.4, 72), (9.5, .45, 76, .7), (10, .95, 74), (11, .95, 72, .7), (12, 2.4, 69, .8), (15, .45, 69, .6), (15.5, .45, 71, .7)]
A1 = A + [(16, 1.4, 74), (17.5, .45, 71, .65), (18, .95, 74), (19, .95, 76), (20, 1.9, 78, .9), (22.5, .45, 75, .7), (23, .95, 71, .8), (24, 1.4, 76), (25.5, .45, 79, .85), (26, .95, 76), (27, .95, 72, .75), (28, 2.8, 74, .85)]
A2 = A + [(16, 1.4, 74), (17.5, .45, 76, .7), (18, .95, 79), (19, .95, 81), (20, 1.9, 83, .95), (22.5, .45, 81, .75), (23, .95, 78, .8), (24, 1.4, 79), (25.5, .45, 76, .8), (26, .95, 74), (27, .95, 69, .75), (28, 3.2, 67, .85)]
B = [(0, 2.9, 76), (3, .95, 79, .8), (4, 2.9, 74), (7, .95, 78, .75), (8, 1.9, 72), (10, 1.9, 76), (12, .95, 78, .85), (13, .95, 76), (14, 1.9, 74), (16, 2.9, 76), (19, .95, 79, .85), (20, 2.9, 75, .85), (23, .95, 79, .85), (24, 1.45, 78), (25.5, .45, 76, .7), (26, .95, 74), (27, .95, 71, .7), (28, 1.45, 72), (29.5, .45, 71, .7), (30, .95, 69), (31, .45, 71, .7), (31.5, .45, 72, .75)]
PA1, PA2, PB = ["G", "Em", "Am", "D", "G", "B7", "C", "D"], ["G", "Em", "Am", "D", "G", "B7", "C", "G6"], ["C", "Bm", "Am", "D", "C", "Cm", "Bm", "Am"]
def music_title():
    s = Song(106, 36 * 4); at = 0; intro = ["G", "Am", "G", "Ds"]; bossa(s, intro, 1, 0); groove(s, 2, 0, .6, False); groove(s, 2, 8, .85); bassline(s, intro[2:], .9, 8); s.play(marimba, [(b, .5, n, v) for b, n, v in ((0, 74, .5), (.5, 78, .4), (1.5, 79, .5), (2.5, 83, .5), (4, 76, .5), (4.5, 79, .4), (5.5, 81, .5), (6.5, 84, .5), (8, 74, .5), (8.5, 78, .4), (9.5, 79, .5), (10.5, 83, .6), (12, 81, .5), (12.5, 79, .5), (13.5, 76, .5), (14.5, 74, .5), (15, 71, .5), (15.5, 72, .5))], .30, .35, .35)
    for part, prog, k in ((A1, PA1, 0), (A2, PA2, 1), (B, PB, 2), (A2, PA2, 3)):
        o = 16 + k * 32; bossa(s, prog, .95, o); bassline(s, prog, 1, o); groove(s, 8, o, 1.0); pads(s, prog, .7 + .5 * (k == 2) + .3 * (k == 3), o)
        if k != 2: s.play(whistle, shift(part, o), .34, .08, .38, hum=.010)
        else: s.play(reed, shift(part, o), .40, .1, .35, hum=.010); s.play(vibes, [(b, d, n - 12 if n > 76 else n, .5) for b, d, n, *_ in shift(part, o)], .20, -.3, .4)
        if k == 1: s.play(marimba, [(b, .5, n - 12, .5) for b, d, n, *_ in shift(part, o)], .26, -.35, .3)
        if k == 3: s.play(marimba, [(b, .5, n, .6) for b, d, n, *_ in shift(part, o)], .26, -.35, .3); s.play(reed, [(b, d, {83: 79, 81: 76, 79: 74, 78: 74, 76: 72, 74: 71, 72: 69, 71: 67, 69: 66, 67: 62}.get(n, n - 5), .5) for b, d, n, *_ in shift(part, o)], .20, .4, .4)
        if k in (0, 2):                                 # answers between the phrases
            for b, n in ((13.5, 74), (14, 78), (14.5, 81), (29.5, 78), (30, 81), (30.5, 84)): s.play(marimba, [(o + b, .4, n, .5)], .24, .4, .4)
    return s.out(1.5, 5200)
def music_play():                                       # quiet, few notes, leaves room for birds and voices
    s = Song(80, 24 * 4); p = ["G", "Em", "C", "Ds", "G", "Bm", "C", "D"]; q = ["Em", "C", "Am", "D", "Em", "C", "Cm", "D"]; arps(s, p, .85, 0, order=(0, 2, 3, 4, 3, 2, 1, 2)); arps(s, q, .85, 32, order=(0, 2, 4, 3, 1, 3, 2, 3)); arps(s, p, .85, 64, order=(0, 2, 3, 4, 3, 2, 1, 2)); pads(s, p + q + p, 1.25); bassline(s, p + q + p, .62, busy=False); 
    for i in range(16): groove(s, 1, 32 + i * 4, .30, False)
    m = [(2, 1.5, 74), (4, 2.5, 78), (9, 1, 79), (10, 2.5, 76), (14.5, 1, 74), (18, 1.5, 74), (20, 2, 73 + 1), (25, 1, 76), (26, 1, 79), (27, 3, 78)]; s.play(vibes, [(b, d, n, .55) for b, d, n in m], .26, .25, .6); s.play(vibes, [(b + 32, d, n, .5) for b, d, n in ((0, 3, 79), (4, 3, 76), (9, 1, 72), (10, 2, 76), (13, 2.5, 74), (17, 3, 79), (21, 2, 83), (24, 3, 79), (28.5, 2.5, 78))], .24, -.2, .6); s.play(vibes, [(b + 64, d, n, .55) for b, d, n in m[:8] + [(26, 1, 74), (27, 3.5, 74)]], .26, .25, .6); s.play(marimba, [(b, .4, n, .4) for b, n in ((44.5, 86), (45, 83), (45.5, 81), (60.5, 81), (61, 83), (61.5, 86), (76, 83), (76.5, 81))], .16, .5, .6); return s.out(2.2, 4200)
def music_menu():
    s = Song(98, 24 * 4); p = ["C", "Am", "F", "D", "C", "Em", "F", "G"]; p = ["Cadd", "Am", "F", "G6", "Cadd", "Em", "F", "G6"]; q = ["F", "G6", "Em", "Am", "F", "G6", "Cadd", "Cadd"]; al = p + p[:6] + ["F", "G6"] + q; al = p + q + p; bossa(s, al, .75, 0, light=False); bassline(s, al, .85); groove(s, 24, 0, .62); pads(s, al, .8)
    riff = lambda c: [CH[c][1][k] + 12 for k in (1, 3, 2, 4, 3, 2)]
    for i, c in enumerate(al):
        for k, n in enumerate(riff(c)): s.play(marimba, [(i * 4 + (0, .75, 1.5, 2, 2.75, 3.5)[k], .4, n, .42 + .12 * (k in (0, 3)))], .24, .35, .3)
    m = [(0, 1.4, 76), (1.5, .45, 79), (2, 1.9, 76), (4, 1.4, 72), (5.5, .45, 74), (6, 1.9, 76), (8, 1.4, 77), (9.5, .45, 76), (10, 1.9, 72), (12, 2.9, 74), (16, 1.4, 76), (17.5, .45, 79), (18, 1.9, 84), (20, 1.4, 83), (21.5, .45, 79), (22, 1.9, 76), (24, 1.4, 77), (25.5, .45, 81), (26, 1.9, 79), (28, 2.9, 74)]; s.play(vibes, [(b, d, n, .6) for b, d, n in m], .30, -.12, .4); s.play(whistle, shift([(b, d, n, .6) for b, d, n in m[:-1]] + [(28, 1.4, 74, .6), (29.5, .45, 76, .6), (30, 1.6, 72, .6)], 64), .24, .1, .45)
    s.play(reed, [(32 + b, d, n, .6) for b, d, n in ((0, 2.9, 69), (3, .9, 72), (4, 3.4, 71), (8, 2.9, 67), (11, .9, 71), (12, 3.4, 72), (16, 2.9, 69), (19, .9, 72), (20, 1.9, 74), (22, 1.9, 71), (24, 5, 72))], .32, .15, .4); return s.out(1.5, 5000)
def music_tense():                                      # last putts: a held breath in E minor
    s = Song(112, 24 * 4); p = ["Em", "Em", "C", "C", "Am", "Am", "B7", "B7"]; q = ["C", "D", "Em", "Em", "Am", "C", "B7", "B7"]; al = p + q + p; pads(s, al, 1.35)
    for i, c in enumerate(al):
        o = i * 4; bs, v = CH[c]; r = bs if bs <= 45 else bs - 12
        for k in range(8): s.play(bass, [(o + k * .5, .42, r, .62 + .2 * (k in (0, 3, 6)))], .36, 0, .05, hum=.002, legato=.85)
        for k, j in enumerate((0, 2, 1, 3, 2, 4, 1, 3)): s.play(marimba, [(o + k * .5, .3, v[j] + (12 if i >= 8 else 0), .40 + .14 * (k in (0, 3, 6)))], .27, .3 - .6 * (k % 2), .35, hum=.002)
        s.put(kick(.7), o, .55, 0, .05); s.put(kick(.5), o + .5, .34, 0, .05); s.put(kick(.45), o + 2, .30, 0, .05)
        for k in range(16): s.put(shaker(.22 + .16 * (k % 4 == 2), .06), o + k * .25, .20, .4, .1)
        if i % 4 == 3: [s.put(rim(.45), o + b, .22, -.4, .4) for b in (2.5, 3, 3.5)]
    s.play(vibes, [(b, d, n, .6) for b, d, n in ((0, 3.5, 71), (4, 3, 76), (8, 3.5, 74), (12, 3, 72), (16, 3.5, 72), (20, 3, 76), (24, 3.5, 75), (28, 3.5, 71))], .26, -.15, .6); s.play(reed, [(b, d, n, .6) for b, d, n in ((32, 3.4, 79), (36, 3.4, 78), (40, 5.5, 76), (47, .9, 74), (48, 3.4, 72), (52, 3.4, 76), (56, 7, 75))], .30, .12, .5); s.play(vibes, [(64 + b, d, n, .65) for b, d, n in ((0, 3.5, 83), (4, 3, 79), (8, 3.5, 79), (12, 3, 76), (16, 3.5, 76), (20, 3, 72), (24, 3.5, 75), (28, 3.5, 78))], .26, -.15, .6); return s.out(2.0, 4200)
def music_result():                                     # scorecard: the title tune at walking pace
    s = Song(90, 24 * 4); al = PA1 + PB + PA2; arps(s, al, .95); bassline(s, al, .8, busy=False); pads(s, al, 1.1); groove(s, 16, 32, .45, False)
    s.play(vibes, [(b, d, n, .65) for b, d, n, *_ in A1], .30, .1, .5); s.play(whistle, shift([(b, d, n, .6) for b, d, n, *_ in B], 32), .26, .05, .5); s.play(vibes, shift([(b, d, n, .65) for b, d, n, *_ in A2], 64), .28, .1, .5); s.play(whistle, shift([(b, d, n, .5) for b, d, n, *_ in A2], 64), .20, -.1, .5); return s.out(2.0, 4600)
def sting(bpm, beats, fn): s = Song(bpm, beats, False); fn(s); return fade(s.out(1.6, 5500), .001, .5)
def chord(s, b, ns, d, ins=vibes, g=.3, v=.8): [s.play(ins, [(b + k * .03, d, n, v)], g, -.4 + .8 * k / max(len(ns) - 1, 1), .4, hum=0) for k, n in enumerate(ns)]
def _birdie(s): s.play(marimba, [(0, .5, 74), (.5, .5, 76), (1, .5, 79), (1.5, .5, 83), (2, 1, 86)], .5, 0, .3, hum=0); s.play(whistle, [(0, .45, 74), (.5, .45, 76), (1, .45, 79), (1.5, .45, 83), (2, 1.8, 86, .9)], .32, 0, .4, hum=0); chord(s, 2, (55, 59, 62, 67, 71), 2, guitar, .36); chord(s, 2, (79, 83, 86), 2); s.put(kick(.7), 2, .7); s.play(bass, [(0, 1.4, 38), (2, 2, 43)], .6, hum=0); [s.put(shaker(.6), k * .5, .4, .4) for k in range(7)]
def _eagle(s): _run(s, (67, 71, 74, 79, 83, 86, 91)); chord(s, 2, (55, 59, 62, 67, 71), 1.2, guitar, .34); chord(s, 3, (57, 60, 64, 69, 72), .8, guitar, .32); chord(s, 4, (55, 62, 67, 71, 74), 3, guitar, .36); s.play(whistle, [(2, .9, 86, .9), (3, .45, 84), (3.5, .45, 88), (4, 2.4, 91, .95)], .33, 0, .4, hum=0); chord(s, 4, (79, 83, 86, 90), 3); s.play(bass, [(2, .9, 43), (3, .9, 38), (4, 2.4, 43)], .62, hum=0); [s.put(kick(.7), b, .7) for b in (2, 3, 4)]; [s.put(shaker(.6), 2 + k * .25, .35, .4) for k in range(12)]; s.play(glock, [(4 + .12 * k, .5, n, .5) for k, n in enumerate((91, 95, 98, 103))], .22, .4, .5, hum=0)
def _run(s, ns): s.play(marimba, [(k * .27, .4, n, .6 + .04 * k) for k, n in enumerate(ns)], .45, 0, .3, hum=0)
def _par(s): s.play(marimba, [(0, .5, 74), (.75, .5, 71), (1.5, 1, 79)], .48, 0, .3, hum=0); chord(s, 1.5, (55, 59, 62, 67), 1.6, guitar, .34); s.play(bass, [(0, 1.3, 38), (1.5, 1.6, 43)], .55, hum=0); chord(s, 1.5, (74, 79), 1.6, vibes, .22)
def _bogey(s): s.play(guitar, [(0, .7, 74), (.75, .7, 72), (1.5, .7, 70), (2.25, 1.8, 67, .7)], .5, 0, .35, hum=0); s.play(bass, [(0, 1.3, 43), (1.5, .7, 41), (2.25, 1.8, 39)], .55, hum=0); chord(s, 2.25, (55, 58, 62, 65), 1.8, guitar, .26, .6); s.play(vibes, [(2.25, 1.6, 74, .4)], .2, .2, .5, hum=0)
def _win(s):
    p = ["G", "C", "G", "D", "C", "D", "G6"]; m = [(0, .9, 79), (1, .45, 79), (1.5, .45, 81), (2, .9, 83), (3, .9, 86), (4, 1.4, 88, .9), (5.5, .45, 86), (6, .9, 84), (7, .9, 88), (8, .9, 86), (9, .45, 83), (9.5, .45, 79), (10, .9, 81), (11, .9, 78), (12, 3.4, 79, .95)]
    for i, c in enumerate(["G", "C", "G"]): bossa(s, [c], .95, i * 4); bassline(s, [c], .95, i * 4)
    chord(s, 12, (55, 59, 62, 67, 71), 4, guitar, .38); groove(s, 3, 0, 1.0); s.play(whistle, m, .33, 0, .4, hum=.005); s.play(marimba, [(b, .5, n - 12, .7) for b, d, n, *_ in m], .34, -.3, .3, hum=0); s.play(reed, [(b, d, n - 5 if n not in (81, 78) else n - 4, .6) for b, d, n, *_ in m], .24, .35, .4, hum=0); chord(s, 12, (79, 83, 86, 91), 4, vibes, .28); s.play(bass, [(12, 3, 43)], .6, hum=0); s.put(kick(.8), 12, .8); s.play(glock, [(12 + .15 * k, .5, n, .6) for k, n in enumerate((91, 95, 98, 103, 107))], .22, .4, .5, hum=0)
def sting_birdie(): return sting(132, 6.5, _birdie)
def sting_eagle(): return sting(132, 10, _eagle)
def sting_par(): return sting(112, 4.6, _par)
def sting_bogey(): return sting(96, 5.6, _bogey)
def sting_win(): return sting(120, 19, _win)
