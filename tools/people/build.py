# SPDX-License-Identifier: Apache-2.0
"""blender -b -P build.py -- <out dir> <name>...  Writes one GLB per person."""
import json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bl, cast, export, hair, people, skin
from body import smooth
from garment import occlusion
from geo import rim, vnormals

TMP = os.environ.get("TMP_TEX", "/tmp/people-tex")


def resize(parts, B, k):
    """Scales a finished person evenly."""
    for p in parts:
        p.v = p.v * k; p.morphs = {m: d * k for m, d in p.morphs.items()}
    for b in B.values(): b["head"], b["tail"] = b["head"] * k, b["tail"] * k


def hands(p, D):
    """Cuts off the hands that have a glove, so the game shows one or the other. The skin ends sunk a little under the edge, so it never comes through a glove."""
    out = [p]
    for sd, (o, u, wrist) in D.hands.items():
        p = out[0]; N = vnormals(p.v, p.F); d = p.v - o; l = d @ u
        # Beyond the wrist, and near the arm: the legs lie beyond it too.
        f = np.where((p.v[:, 0] * (1 if sd == "l" else -1) > .2) & (np.linalg.norm(d - l[:, None] * u, axis=1) < .15), l - wrist, -1)
        for name, k in (("skin", [min(f[q]) < .012 for q in p.F]), ("bare_" + sd, [max(f[q]) > 0 for q in p.F])):
            F = [q for q, x in zip(p.F, k) if x]; ids = np.unique(np.concatenate(F)); mp = {a: b for b, a in enumerate(ids)}
            c = skin.Part(name, p.v[ids], [[mp[i] for i in q] for q in F], [t for t, x in zip(p.uv, k) if x], p.W[ids], {m: d[ids] for m, d in p.morphs.items()} if name == "skin" else {}, dict(p.mat, name="skin"))
            if name == "skin": c.v = c.v - N[ids] * (.0045 * (f[ids] > 0))[:, None]
            else: c.n = N[ids]
            out = [c] + out[1:] if name == "skin" else out + [c]
    return out


def build(name, out):
    t0 = time.time()
    bl.clear()
    h, D, H, cloth = getattr(cast, name)()
    look = dict(h.spec["look"])
    if "hair_shadow" in look: look["shade_zone"] = hair.scalp_zone(hair.line([(a, e - look["hair_shadow"][2]) for a, e in look["hairline"]]), look["hair_shadow"][3])
    if "scalp" in look: look["scalp_zone"] = hair.scalp_zone(hair.line(look.get("hairline", hair.HAIRLINE_F if h.spec["macro"]["gender"] < .5 else hair.HAIRLINE_M)), look.get("scalp_soft", 5))
    parts = list(D.parts)
    hp = H.part(h.spec["hair"]) if H else None
    geo = {k: g.geometry() for k, (g, _, _) in cloth.items()}
    solids = [g for k, g in geo.items() if not k.startswith("glove_")] + [(p.v, p.F) for p in parts]
    hv = [(hp.v, hp.F)] if hp else []
    # skin first: its shade needs everything that sits on it
    keep = [f for f in h.bodyF if not all(h_ for h_ in D.hidden[f])]
    ao = np.ones(len(h.v)); ids = np.unique(np.concatenate(keep)); mp = {a: b for b, a in enumerate(ids)}
    ao[ids] = occlusion(h.v[ids], [[mp[i] for i in f] for f in keep], solids + hv, rays=32, dist=.07)
    sp = skin.skin(h, D.hidden, look, look.get("size", 2048), ao)
    hw = sp.W[:, h.names.index("head")] + sp.W[:, h.names.index("neck_01")]
    if look.get("fine"):    # the face keeps its points, the rest goes back to a light mesh
        n = sum(len(f) - 2 for f in sp.F); e = (h.J["l-eye"] + h.J["r-eye"]) / 2; q = (sp.v - e) / (h.J["l-eye"][0] - h.J["r-eye"][0]); near = np.exp(-(np.maximum(np.linalg.norm((q - [0, -.45, .2]) / [1.05, 1.35, 1.1], axis=1) - .75, 0) / .25) ** 2)
        wrist = np.max([smooth(.07, .035, np.abs((sp.v - o) @ u - w)) * (np.linalg.norm(sp.v - o, axis=1) < .2) for o, u, w in D.hands.values()], 0) if D.hands and look.get("fine_wrist") else 0    # a clean edge under the glove
        parts.insert(0, skin.thin(sp, look["fine"] / n, np.maximum(near * .72 + .12 * np.clip(hw, 0, 1), .5 * wrist), facing=.012))
    else: parts.insert(0, skin.thin(sp, .74, np.clip(hw, 0, 1)))
    if look.get("needles"): parts[0] = skin.needles(parts[0], look["needles"])
    if D.hands: parts[0:1] = hands(parts[0], D)
    parts[1:1] = [skin.eyes(h, look), skin.lashes(h, look), skin.brows(h, look), skin.mouth(h, look)]
    if hp: parts.append(hp)
    if hp and h.spec["hair"].get("shade"): hp.tint = 1 - h.spec["hair"]["shade"] * np.clip(1 - occlusion(hp.v, hp.F, [(sp.v, sp.F)], rays=36, dist=.05), 0, 1) ** .8
    if h.spec["hair"].get("line") and h.spec["hair"].get("fringe"):    # a painted hairline
        import hair_a; q = h.spec["hair"]; parts.append(hair_a.fringe(h, dict(q, col=q.get("short", q["col"]))))
    sk = (h.v[ids], [[mp[i] for i in f] for f in keep])
    for k, (g, fn, size) in cloth.items():
        a = occlusion(*geo[k], [sk] + [s for q, s in geo.items() if q != k and q not in D.clear.get(k, ())], rays=32, dist=.10)
        p = g.finish(size, fn, a, name=k, **getattr(D, "mats", {}).get(k, {}))
        if k in D.double: p.mat["double"] = True
        parts.append(skin.thin(p, D.thin[k], rim(p.v, p.F, .20) if k in D.rims else None) if k in D.thin else p)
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
        if n.startswith("fan_"):
            import crowd
            crowd.build(int(n[4:]), a[0], TMP)
        else: build(n, a[0])
