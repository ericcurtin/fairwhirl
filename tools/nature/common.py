# SPDX-License-Identifier: Apache-2.0
"""Paths and small image helpers."""
import os
import numpy as np
from PIL import Image, ImageFile

SRC = os.environ.get("SRC", "/fw/assets-src/nature")
OUT = os.environ.get("OUT", "/fw/assets-bundle")
TMP = os.environ.get("TMP_NATURE", "/fw/tmp/nature")
Image.MAX_IMAGE_PIXELS = None
ImageFile.MAXBLOCK = 1 << 26


def lin(s):
    s = np.asarray(s, np.float32)
    return np.where(s <= 0.04045, s / 12.92, ((s + 0.055) / 1.055) ** 2.4)


def srgb(l):
    l = np.clip(l, 0, 1)
    return np.where(l <= 0.0031308, l * 12.92, 1.055 * l ** (1 / 2.4) - 0.055)


def load(p, size=None, mode="RGB"):
    im = Image.open(p)
    if im.mode.startswith("I"):
        a = np.asarray(im, np.float32) / 65535
        im = Image.fromarray(a)
        if size:
            im = im.resize((size, size), Image.LANCZOS)
        return np.asarray(im)
    im = im.convert(mode)
    if size:
        im = im.resize((size, size), Image.LANCZOS)
    return np.asarray(im, np.float32) / 255


def save(p, a, q=90):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    im = Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8))
    if p.endswith("jpg"):
        im.save(p, quality=q, subsampling=0 if "_n" in p else 2, optimize=True)
    else:
        im.save(p, optimize=True)


def lum(a):
    return a @ np.array([0.2126, 0.7152, 0.0722], np.float32)


def blur(a, s):
    """Wrapping gaussian blur, so tiles stay seamless."""
    from scipy.ndimage import gaussian_filter
    return gaussian_filter(a, (s, s) + (0,) * (a.ndim - 2), mode="wrap")


def normal_from_height(h, k):
    """OpenGL normal map (+Y up) from a tiling height field; k = slope scale."""
    dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * 0.5 * k
    dy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * 0.5 * k
    n = np.dstack([-dx, dy, np.ones_like(h)])
    return n / np.linalg.norm(n, axis=2, keepdims=True) * 0.5 + 0.5


def fnoise(n, beta, seed, lo=1, hi=1e9, aniso=(1, 1)):
    """Tiling noise with a power law spectrum, 0..1 with mean near 0.5."""
    r = np.random.default_rng(seed)
    f = np.fft.fft2(r.standard_normal((n, n)))
    y, x = np.meshgrid(np.fft.fftfreq(n, 1 / n), np.fft.fftfreq(n, 1 / n), indexing="ij")
    k = np.hypot(x * aniso[0], y * aniso[1])
    k[0, 0] = 1
    f *= k ** (-beta / 2) * (k >= lo) * (k <= hi)
    f[0, 0] = 0
    a = np.fft.ifft2(f).real
    return np.clip(a / a.std() * 0.18 + 0.5, 0, 1).astype(np.float32)
