# SPDX-License-Identifier: Apache-2.0
"""blender -b -P build.py -- <out dir> <name>...  Writes one GLB per person."""
import json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bl, cast, export, hair, people, skin
from garment import occlusion

TMP = os.environ.get("TMP_TEX", "/tmp/people-tex")


def resize(parts, B, k):
    """Scales a finished person evenly."""
    for p in parts:
        p.v = p.v * k; p.morphs = {m: d * k for m, d in p.morphs.items()}
    for b in B.values(): b["head"], b["tail"] = b["head"] * k, b["tail"] * k


def build(name, out):
    t0 = time.time()
    bl.clear()
    h, D, H, cloth = getattr(cast, name)()
    look = dict(h.spec["look"])
    if "scalp" in look: look["scalp_zone"] = hair.scalp_zone(hair.line(look.get("hairline", hair.HAIRLINE_F if h.spec["macro"]["gender"] < .5 else hair.HAIRLINE_M)), look.get("scalp_soft", 5))
    parts = list(D.parts)
    hp = H.part(h.spec["hair"]) if H else None
    geo = {k: g.geometry() for k, (g, _, _) in cloth.items()}
    solids = list(geo.values()) + [(p.v, p.F) for p in parts]
    hv = [(hp.v, hp.F)] if hp else []
    # skin first: its shade needs everything that sits on it
    keep = [f for f in h.bodyF if not all(h_ for h_ in D.hidden[f])]
    ao = np.ones(len(h.v)); ids = np.unique(np.concatenate(keep)); mp = {a: b for b, a in enumerate(ids)}
    ao[ids] = occlusion(h.v[ids], [[mp[i] for i in f] for f in keep], solids + hv, rays=32, dist=.07)
    sp = skin.skin(h, D.hidden, look, 2048, ao)
    hw = sp.W[:, h.names.index("head")] + sp.W[:, h.names.index("neck_01")]
    if look.get("fine"):    # the face keeps its points, the rest goes back to a light mesh
        n = sum(len(f) - 2 for f in sp.F); e = (h.J["l-eye"] + h.J["r-eye"]) / 2; q = (sp.v - e) / (h.J["l-eye"][0] - h.J["r-eye"][0]); near = np.exp(-(np.maximum(np.linalg.norm((q - [0, -.45, .2]) / [1.05, 1.35, 1.1], axis=1) - .75, 0) / .25) ** 2)
        parts.insert(0, skin.thin(sp, look["fine"] / n, near * .72 + .12 * np.clip(hw, 0, 1), facing=.012))
    else: parts.insert(0, skin.thin(sp, .74, np.clip(hw, 0, 1)))
    parts[1:1] = [skin.eyes(h, look), skin.lashes(h, look), skin.brows(h, look), skin.mouth(h, look)]
    if hp: parts.append(hp)
    if hp and h.spec["hair"].get("shade"): hp.tint = 1 - h.spec["hair"]["shade"] * np.clip(1 - occlusion(hp.v, hp.F, [(sp.v, sp.F)], rays=36, dist=.05), 0, 1) ** .8
    if h.spec["hair"].get("fringe"): import hair_a; parts.append(hair_a.fringe(h, h.spec["hair"]))
    sk = (h.v[ids], [[mp[i] for i in f] for f in keep])
    for k, (g, fn, size) in cloth.items():
        a = occlusion(*geo[k], [sk] + [s for q, s in geo.items() if q != k and q not in D.clear.get(k, ())], rays=32, dist=.10)
        p = g.finish(size, fn, a, name=k)
        if k in D.double: p.mat["double"] = True
        parts.append(skin.thin(p, D.thin[k]) if k in D.thin else p)
    for f in getattr(h, "extra", []): parts += f(h, D)
    # soles on the ground
    lo = min(p.v[:, 1].min() for p in parts)
    for p in parts: p.v = p.v - [0, lo, 0]
    B = {k: dict(b, head=b["head"] - [0, lo, 0], tail=b["tail"] - [0, lo, 0]) for k, b in h.bones.items()}
    for sd in "lr":
        n = cast.palm_normal(h, sd)
        for k in B:
            if k.endswith("_" + sd) and k.split("_")[0] in ("hand", "index", "middle", "ring", "pinky"): B[k]["z"] = -n
    resize(parts, B, h.spec.get("scale", 1))
    path = f"{out}/{name}.glb"
    export.write(parts, B, path, f"{TMP}/{name}")
    tri = {p.name: sum(len(f) - 2 for f in p.F) for p in parts}
    joints = {k: [round(float(x), 4) for x in b["head"]] for k, b in B.items()}
    print("BUILT", name, sum(tri.values()), tri, f"{os.path.getsize(path) / 1e6:.2f} MB", f"{time.time() - t0:.0f} s")
    os.makedirs(f"{TMP}/info", exist_ok=True)
    json.dump(dict(tri=tri, joints=joints), open(f"{TMP}/info/{name}.json", "w"), indent=1)


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(a[0], exist_ok=True)
    for n in a[1:]:
        if n.startswith("crowd_"):
            import crowd
            crowd.build(int(n[6:]), a[0], TMP)
        else: build(n, a[0])
