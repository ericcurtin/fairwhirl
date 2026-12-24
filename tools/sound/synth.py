# SPDX-License-Identifier: Apache-2.0
"""Instruments, filters and mixing helpers. All signals are float arrays at 44.1 kHz."""
import subprocess, functools
import numpy as np
from scipy import signal as sg
SR = 44100; TAU = 2 * np.pi
rng = np.random.default_rng(11)
def t_(d): return np.arange(int(d * SR)) / SR
def db(x): return 10 ** (x / 20)
def midi(n): return 440 * 2 ** ((n - 69) / 12)
def noise(d): return rng.standard_normal(int(d * SR))
def bp(x, lo, hi, o=2): return sg.sosfilt(sg.butter(o, [lo, min(hi, SR * .49)], "band", fs=SR, output="sos"), x, axis=0)
def lp(x, f, o=2): return sg.sosfilt(sg.butter(o, f, "low", fs=SR, output="sos"), x, axis=0)
def hp(x, f, o=2): return sg.sosfilt(sg.butter(o, f, "high", fs=SR, output="sos"), x, axis=0)
def env(d, a=.002, k=6.0): t = t_(d); return np.minimum(t / max(a, 1e-5), 1) * np.exp(-k * t / d)
def modes(d, fs, amps, decs, jit=0.0):
    """Struck body: decaying partials, decs are times to -60 dB."""
    t = t_(d); y = np.zeros(len(t))
    for f, a, c in zip(fs, amps, decs): y += a * np.sin(TAU * f * (1 + jit * rng.standard_normal()) * t + rng.uniform(0, .6)) * np.exp(-6.91 * t / c)
    return y
def thump(d, f0, f1, k=30, dec=8): t = t_(d); return np.sin(TAU * np.cumsum(f1 + (f0 - f1) * np.exp(-k * t)) / SR) * np.exp(-dec * t / d) * np.minimum(t / .0015, 1)
def add(y, x, at=0.0, g=1.0):
    i = int(at * SR); n = min(len(x), len(y) - i)
    if n > 0: y[i:i + n] += (x[:n] if x.ndim == y.ndim else np.repeat(x[:n, None], 2, 1)) * g
    return y
def st(x): return x if x.ndim == 2 else np.stack([x, x], 1)
def pan(x, p): a = (p + 1) * np.pi / 4; return np.stack([x * np.cos(a), x * np.sin(a)], 1) * 1.2
@functools.lru_cache(None)
def ir(d, damp, seed=3, pre=.012):
    r = np.random.default_rng(seed); n = int(d * SR); t = np.arange(n) / SR; y = r.standard_normal((n, 2)) * np.exp(-6.91 * t / d)[:, None]; dark = lp(y, damp, 1); y = y * np.exp(-t * 9 / d)[:, None] * .5 + dark; y[: int(pre * SR)] = 0
    for k in range(7): i = int((.008 + .011 * k + r.uniform(0, .006)) * SR); y[i, k % 2] += 3.2 * .8 ** k
    return y / np.sqrt((y ** 2).sum(0))
def reverb(x, wet=.2, d=1.4, damp=4000, circular=False):
    x = st(x); h = ir(d, damp)
    if circular: n = len(x); w = np.fft.irfft(np.fft.rfft(x, axis=0) * np.fft.rfft(np.pad(h, ((0, n - len(h)), (0, 0))), axis=0), n, axis=0); return x + w * wet
    y = np.pad(x, ((0, len(h)), (0, 0))); return y + sg.fftconvolve(y, h, axes=0)[: len(y)] * wet
def outdoor(x, g=.10):
    """A few far echoes, as from trees and hills."""
    x = st(x); y = np.pad(x, ((0, int(.55 * SR)), (0, 0)))
    for d, a, f in ((.055, .5, 3000), (.11, .35, 2200), (.19, .28, 1600), (.31, .16, 1100)): e = lp(x, f); add(y, e[:, ::-1] if d > .1 else e, d, g * a * 2)
    return y
def load(p, start=0.0, dur=None):
    a = ["ffmpeg", "-v", "error", "-ss", str(start)] + (["-t", str(dur)] if dur else []) + ["-i", p, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"]; return np.frombuffer(subprocess.run(a, capture_output=True, check=True).stdout, np.float32).reshape(-1, 2).astype(float)
def speed(x, r): n = int(len(x) / r); i = np.linspace(0, len(x) - 1, n); return np.stack([np.interp(i, np.arange(len(x)), x[:, c]) for c in range(2)], 1)
def fade(x, a=.005, b=.05):
    x = x.copy(); n, m = int(a * SR), int(b * SR); e = np.ones(len(x)); e[:n] = np.linspace(0, 1, n) if n else 1
    if m: e[-m:] *= np.cos(np.linspace(0, np.pi / 2, m)) ** 2
    return x * (e[:, None] if x.ndim == 2 else e)
def trim(x, th=-55):
    m = np.abs(st(x)).max(1); i = np.nonzero(m > db(th) * m.max())[0]; return x[max(i[0] - 60, 0): i[-1] + 1]
def loop(x, xf):
    """Equal-power blend of the tail into the head."""
    n = int(xf * SR); a = np.linspace(0, np.pi / 2, n)[:, None]; y = x[: len(x) - n].copy(); y[:n] = x[:n] * np.sin(a) + x[-n:] * np.cos(a); return y
def limit(x, peak=-1.5, rms=None):
    """Scales to a loudness, then rounds off the peaks that remain."""
    p = db(peak); a = np.abs(x).max()
    if rms is None: return x * p / a
    x = x * db(rms) / np.sqrt((x ** 2).mean()); m = np.abs(st(x)).max(1); n = int(.004 * SR); need = np.minimum(1, p / np.maximum(m, 1e-9))
    if need.min() < 1:
        from scipy.ndimage import minimum_filter1d, uniform_filter1d
        g = uniform_filter1d(minimum_filter1d(need, 2 * n + 1, mode="wrap"), 2 * n + 1, mode="wrap"); x = x * (g[:, None] if x.ndim == 2 else g)
    return x * min(1, p / np.abs(x).max())
def save(x, path, q=5):
    x = np.clip(st(x), -1, 1).astype("<f4"); subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", str(q), path], input=x.tobytes(), check=True)

# ---------- instruments: each returns a mono note ----------
_c = {}
def cached(f):
    @functools.wraps(f)
    def w(n, d, v=.8, **k):
        key = (f.__name__, n, round(d, 3), round(v, 1), tuple(k.items()))
        if key not in _c: _c[key] = f(n, d, round(v, 1), **k)
        return _c[key]
    return w
def string(f0, d, t60, bright, pick, burst, seed):
    """Plucked string: noise burst round a damped, tuned delay loop."""
    r = np.random.default_rng(seed); n = int(d * SR); per = SR / f0; h = bright; dl = per - 1; N = int(dl); fr = dl - N; g = 10 ** (-3 / (f0 * t60)); a = np.zeros(N + 4); a[0] = 1; a[N: N + 4] -= g * np.convolve([h, 1 - 2 * h, h], [1 - fr, fr])
    x = np.zeros(n); m = int(per); e = lp(np.pad(r.standard_normal(m), (0, 8)), burst, 1)[:m]; e -= e.mean(); k = max(1, int(per * pick)); x[:m] = e; x[k: k + m] -= e * .9; return sg.lfilter([1], a, x)
@cached
def guitar(n, d, v):
    f = midi(n); L = d + .5; y = string(f, L, 3.2 * (220 / f) ** .5, .10, .22, 1500 + 3800 * v, n * 7 + int(v * 10)); y = y + .5 * bp(y, 90, 130, 1) + .55 * bp(y, 190, 260, 1); y = lp(hp(y, 70), 5200, 1); t = t_(L); y *= np.where(t < d, 1, np.exp(-(t - d) * 14)); y[:400] += bp(rng.standard_normal(400), 1500, 5000) * .02 * v; return fade(y / np.abs(y).max() * v, .0008, .03)
@cached
def bass(n, d, v):
    f = midi(n); L = d + .12; y = string(f, L, 1.9, .24, .30, 900, n); t = t_(L); y = lp(y, 1100, 1); y /= np.abs(y).max(); y += .55 * np.sin(TAU * f * t) * np.exp(-2.2 * t) * np.minimum(t / .008, 1) + .10 * np.sin(TAU * 2 * f * t) * np.exp(-4 * t); y *= np.where(t < d, 1, np.exp(-(t - d) * 38)); return fade(y / np.abs(y).max() * v, .003, .02)
@cached
def marimba(n, d, v): f = midi(n); L = 1.1; y = modes(L, (f, f * 3.98, f * 9.4), (1, .22 * v, .07 * v), (min(1.0, 260 / f), .16, .06)); y += .10 * v * bp(noise(L), 400, 2400) * np.exp(-t_(L) * 160); return fade(y / np.abs(y).max() * v, .0008, .05)
@cached
def vibes(n, d, v): f = midi(n); L = d + 1.2; t = t_(L); y = modes(L, (f, f * 4.0, f * 10.1), (1, .16 * v, .03 * v), (3.4, 1.0, .2)) * (1 + .16 * np.sin(TAU * 4.6 * t)); y *= np.where(t < d, 1, np.exp(-(t - d) * 4)); return fade(y / np.abs(y).max() * v, .0015, .1)
@cached
def glock(n, d, v): f = midi(n); L = 1.6; y = modes(L, (f, f * 2.76, f * 5.4, f * 8.93), (1, .35, .14, .05), (1.5, .8, .35, .15)); return fade(y / np.abs(y).max() * v, .0005, .1)
@cached
def whistle(n, d, v):
    """Soft whistled lead with breath and late vibrato."""
    f = midi(n); L = d + .10; t = t_(L); vib = .0065 * np.sin(TAU * 5.4 * t + .3) * np.clip((t - .16) / .25, 0, 1); sc = -.045 * np.exp(-t * 38); ph = TAU * np.cumsum(f * (1 + vib + sc)) / SR; a = np.minimum(t / .035, 1) * np.where(t < d, 1, np.exp(-(t - d) * 40)) * (1 - .22 * np.clip(t / max(d, .1), 0, 1)); y = np.sin(ph) + .13 * np.sin(2 * ph + .4) + .035 * np.sin(3 * ph); br = bp(noise(L), f * .92, min(f * 1.1, 15000), 1) * .16 + hp(noise(L), 5000, 1) * .010; return fade((y + br) * a * v * .8, .003, .02)
@cached
def reed(n, d, v):
    """Accordion-like reeds, two slightly apart."""
    f = midi(n); L = d + .15; t = t_(L); y = np.zeros(len(t))
    for det in (.9975, 1.0035):
        for k in range(1, 12): y += np.sin(TAU * f * det * k * t + k) * (1 / k ** 1.15) * (1 if k % 2 else .55)
    a = np.minimum(t / .06, 1) * np.where(t < d, 1, np.exp(-(t - d) * 24)); return fade(lp(y, 2600, 1) * a * v * .3, .005, .03)
@cached
def padv(n, d, v):
    f = midi(n); L = d + 1.4; t = t_(L); y = np.zeros(len(t))
    for det in (-.0045, 0, .005):
        for k in range(1, 9): y += np.sin(TAU * f * (1 + det) * k * t + rng.uniform(0, 6)) / k ** 1.7
    a = np.clip(t / .7, 0, 1) ** 1.5 * np.where(t < d, 1, np.exp(-(t - d) * 3)); return fade(lp(y, 1500, 1) * a * v * .25, .01, .2)
def shaker(v=.5, d=.09): return hp(noise(d), 5200) * np.minimum(t_(d) / .018, 1) * np.exp(-t_(d) * 45) * v * .5
def kick(v=.6): return (thump(.28, 120, 52, 38, 7) + .05 * lp(noise(.28), 900) * np.exp(-t_(.28) * 90)) * v
def rim(v=.5): return (modes(.09, (1720, 2480, 520), (.7, .4, .5), (.05, .03, .05)) + .12 * hp(noise(.09), 2000) * np.exp(-t_(.09) * 220)) * v * .6
def conga(n, v=.6, d=.32): f = midi(n); t = t_(d); return (np.sin(TAU * np.cumsum(f * (1 + .10 * np.exp(-t * 60))) / SR) * np.exp(-t * 15) + .3 * np.sin(TAU * f * 1.58 * t) * np.exp(-t * 34) + .18 * bp(noise(d), 700, 3500) * np.exp(-t * 130)) * v
def brush(v=.4, d=.16): return bp(noise(d), 1800, 9000, 1) * np.minimum(t_(d) / .008, 1) * np.exp(-t_(d) * 26) * v * .32

class Song:
    """Mixes notes into a ring buffer, so tails wrap round and the loop has no seam."""
    def __init__(s, bpm, beats, ring=True): s.b = 60 / bpm; s.n = int(round(beats * s.b * SR / 1024)) * 1024 if ring else int(beats * s.b * SR); s.b = s.n / SR / beats if ring else s.b; s.dry = np.zeros((s.n, 2)); s.send = np.zeros((s.n, 2)); s.ring = ring
    def put(s, x, beat, g=1.0, p=0.0, wet=.3):
        i = int(beat * s.b * SR); y = pan(x, p) * g
        if s.ring: k = (i + np.arange(len(y))) % s.n; np.add.at(s.dry, k, y); np.add.at(s.send, k, y * wet)
        else: n = min(len(y), s.n - i); s.dry[i: i + n] += y[:n]; s.send[i: i + n] += y[:n] * wet
    def play(s, ins, notes, g=1.0, p=0.0, wet=.3, at=0.0, legato=.95, hum=.008):
        for q in notes: b, d, n = q[:3]; v = q[3] if len(q) > 3 else .8; s.put(ins(n, d * s.b * legato, v), at + b + max(0, rng.normal(0, hum) / s.b if b or at else 0), g, p, wet)
    def out(s, d=1.7, damp=4500):
        h = ir(d, damp); n = s.n
        if s.ring: w = np.fft.irfft(np.fft.rfft(s.send, axis=0) * np.fft.rfft(np.pad(h, ((0, n - len(h)), (0, 0))), axis=0), n, axis=0)
        else: w = sg.fftconvolve(s.send, h, axes=0)[:n]
        y = s.dry + w; return hp(np.concatenate([y, y]), 32, 2)[n:] if s.ring else hp(y, 32, 2)
