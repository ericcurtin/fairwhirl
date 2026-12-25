# SPDX-License-Identifier: Apache-2.0
"""Cuts the photographs of the studio word `portraits` to head and shoulders on a clear ground.
portraits.py in-dir master-dir out-dir   512 pixels for the masters, 256 for the game (it makes the smaller levels itself)
portraits.py --list out-dir   writes face/sources.toml for the portraits there"""
import glob, os, sys
import numpy as np
from PIL import Image

# Metres seen in the photograph, and at least in the portrait. The face is in the middle.
SEEN, LEAST = 1.1, 0.46


def small(a, n):
    """Lanczos on premultiplied linear light."""
    return np.dstack([np.asarray(Image.fromarray(a[..., k]).resize((n, n), Image.LANCZOS)) for k in range(4)])


def picture(a):
    al = np.clip(a[..., 3:], 0, 1)
    c = np.clip(a[..., :3] / np.maximum(al, 1e-3), 0, 1)
    c = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)
    return Image.fromarray((np.dstack([c, al]) * 255 + 0.5).astype(np.uint8))


def main(src, masters, out):
    os.makedirs(masters, exist_ok=True)
    os.makedirs(out, exist_ok=True)
    for f in sorted(glob.glob(f"{src}/*.png")):
        name = os.path.basename(f)
        a = np.asarray(Image.open(f).convert("RGBA"), np.float32) / 255
        n = len(a)
        m = n / SEEN
        c = np.where(a[..., :3] <= 0.04045, a[..., :3] / 12.92, ((a[..., :3] + 0.055) / 1.055) ** 2.4)
        # The clear ground is black, so the colour at an edge is already weighted.
        a = np.dstack([c, a[..., 3]]).astype(np.float32)
        full = a[..., 3] > 0.5
        rows = np.flatnonzero(full.sum(1) > 6)
        top = rows[0] / m - SEEN / 2
        head = full[: n // 2 + int(0.05 * m)]
        cols = np.flatnonzero(head.sum(0) > 6)
        # Hair and hats fit in, with some air above.
        side = max(LEAST, (0.25 - top) / 0.95, min(0.58, (cols[-1] - cols[0]) / m * 1.03))
        y0 = 0.25 - side + 0.2 * max(0, side - (0.25 - top) / 0.95)
        x0 = 0.6 * ((cols[0] + cols[-1]) / 2 / m - SEEN / 2) - side / 2
        px = lambda v: int(round((v + SEEN / 2) * m))
        s = int(side * m)
        y, x = max(0, px(y0)), px(x0)
        a = a[y : y + s, x : x + s]
        picture(small(a, 512)).save(f"{masters}/{name}", optimize=True)
        picture(small(a, 256)).save(f"{out}/{name}", optimize=True)
        print(name, f"{side:.2f} m", os.path.getsize(f"{out}/{name}") // 1024, "KB")


def listing(out):
    who = "Fairwhirl project; MakeHuman team and others for the bodies, as listed for the models"
    t = "# SPDX-License-Identifier: Apache-2.0\n# Pictures of our people, taken by the game. Written by portraits.py --list.\n"
    for f in sorted(glob.glob(f"{out}/*.png")):
        t += f'\n[[file]]\npath = "people/face/{os.path.basename(f)}"\nauthor = "{who}"\n'
        t += 'licence = "CC0-1.0"\nsource = []\nmade_by = "tools/people/portraits.sh"\n'
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "face")
    os.makedirs(here, exist_ok=True)
    open(f"{here}/sources.toml", "w").write(t)


if sys.argv[1] == "--list":
    listing(sys.argv[2])
else:
    main(*sys.argv[1:])
