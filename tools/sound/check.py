# SPDX-License-Identifier: Apache-2.0
"""Checks the finished files: length, peak, loop join, and draws spectrograms. Usage: check.py <sound dir> <sheet.png>"""
import sys, json
import numpy as np
from PIL import Image, ImageDraw
from scipy import signal as sg
from synth import load, SR
D = sys.argv[1].rstrip("/") + "/"; J = json.load(open(D + "sound.json"))["sounds"]; bad = 0; W, H = 300, 150; C = 6
sheet = Image.new("RGB", (W * C, (H + 14) * -(-len(J) // C)), "white"); dr = ImageDraw.Draw(sheet)
for i, (n, s) in enumerate(J.items()):
    x = load(D + s["file"]); pk = np.abs(x).max(); msg = ""
    if s["loop"] and len(x) != s["samples"] or abs(len(x) - s["samples"]) > 1100: msg += f" length {len(x)} != {s['samples']}"; bad += 1
    if pk >= .999: msg += " CLIPS"; bad += 1
    if s["loop"]:                                       # the join must look like any other place in the file
        y = np.concatenate([x[-SR:], x[:SR]]).mean(1); a = x.mean(1); f = lambda z: np.log(np.abs(np.fft.rfft(z * np.hanning(1024))) + 1e-5); flux = lambda z, k: np.maximum(f(z[k: k + 1024]) - f(z[k - 1024: k]), 0).mean(); j = flux(y, SR); r = np.random.default_rng(0).integers(2048, len(a) - 2048, 400); q = np.array([flux(a, k) for k in r]); step = abs(y[SR] - y[SR - 1]); typ = np.percentile(np.abs(np.diff(a)), 99.5); lv = 20 * np.log10(np.sqrt((x[:SR] ** 2).mean() / (x[-SR:] ** 2).mean())); msg += f" join: step {step:.4f} (99.5% of steps < {typ:.4f}), flux rank {(q < j).mean() * 100:.0f}%, level change {lv:+.1f} dB"; bad += step > typ * 1.5
    f, t, S = sg.spectrogram(x.mean(1), SR, nperseg=1024, noverlap=1024 - max(64, min(512, len(x) // 400))); m = np.geomspace(60, 16000, H); S = np.stack([np.interp(m, f, S[:, k]) for k in range(S.shape[1])], 1)[::-1]; S = np.clip((10 * np.log10(S + 1e-12) + 100) / 75, 0, 1); im = Image.fromarray((np.stack([np.clip(S * 1.8, 0, 1), np.clip(S * 1.8 - .7, 0, 1), np.clip(.5 - abs(S - .35), 0, 1)], -1) * 255).astype(np.uint8)).resize((W - 4, H)); sheet.paste(im, (i % C * W, i // C * (H + 14))); dr.text((i % C * W + 2, i // C * (H + 14) + H), f"{n} {s['seconds']}s", fill="black"); print(f"{n:20s} {len(x) / SR:7.2f}s peak {pk:.2f}{msg}")
sheet.save(sys.argv[2]); print("problems:", bad); sys.exit(bad > 0)
