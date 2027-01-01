# SPDX-License-Identifier: Apache-2.0
"""Checks finished people: skeleton, weights, bind matrices, morph names, sizes. python3 check.py <dir or files>"""
import json, os, struct, sys
import numpy as np

MORPHS = "blink_l blink_r smile laugh frown angry surprise sad jaw_open smirk brows_up".split()
TYPES = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def check(path):
    d = open(path, "rb").read(); n = struct.unpack("<I", d[12:16])[0]
    js, b = json.loads(d[20:20 + n]), d[28 + n:]

    def acc(i):
        a = js["accessors"][i]; v = js["bufferViews"][a["bufferView"]]; w = WIDTH[a["type"]]; t = np.dtype(TYPES[a["componentType"]])
        o = v.get("byteOffset", 0) + a.get("byteOffset", 0); s = v.get("byteStride", w * t.itemsize)
        assert s == w * t.itemsize, "interleaved"
        x = np.frombuffer(b, t, a["count"] * w, o).reshape(-1, w)
        return x / np.iinfo(t).max if a.get("normalized") else x
    bad = []; N = js["nodes"]; M = {}

    def world(i, p):
        q = N[i]; T = np.eye(4)
        if "matrix" in q: T = np.array(q["matrix"], float).reshape(4, 4).T
        else:
            x, y, z, w = q.get("rotation", (0, 0, 0, 1)); s = q.get("scale", (1, 1, 1))
            T[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * s
            T[:3, 3] = q.get("translation", (0, 0, 0))
        M[i] = p @ T
        for c in q.get("children", []): world(c, M[i])
    for r in js["scenes"][js.get("scene", 0)]["nodes"]: world(r, np.eye(4))
    crowd = os.path.basename(path).startswith(("fan_", "guest_")); tri = 0; low, high = 9, -9; names = []
    for s in js["skins"]:
        ib = acc(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        e = max(np.abs(M[j] @ m - np.eye(4)).max() for j, m in zip(s["joints"], ib))
        if e > 1e-3: bad.append(f"bind matrices off by {e:.4f}")
    bones = [N[j]["name"] for j in js["skins"][0]["joints"]]
    for q in N:
        if "mesh" not in q: continue
        m = js["meshes"][q["mesh"]]; names.append(q["name"])
        if len(m["primitives"]) != 1: bad.append(q["name"] + ": more than one material")
        for p in m["primitives"]:
            a = p["attributes"]; v = acc(a["POSITION"]); tri += len(acc(p["indices"])) // 3; low, high = min(low, v[:, 1].min()), max(high, v[:, 1].max())
            if "JOINTS_1" in a: bad.append(q["name"] + ": more than 4 bones per vertex")
            w = acc(a["WEIGHTS_0"]).astype(float).sum(1) / (65535 if js["accessors"][a["WEIGHTS_0"]].get("normalized") else 1)
            if np.abs(w - 1).max() > .02: bad.append(q["name"] + ": weights do not add up to 1")
            if not np.isfinite(v).all(): bad.append(q["name"] + ": broken positions")
            if q["name"].startswith("bare_") and np.ptp(v, axis=0).max() > .3: bad.append(q["name"] + ": more than a hand")
        if q["name"] in ("skin", "lashes", "brows", "mouth", "moustache") and m.get("extras", {}).get("targetNames") != MORPHS: bad.append(q["name"] + ": morph names")
    if js.get("animations"): bad.append("has animations")
    if abs(low) > .002: bad.append(f"soles at {low:.3f}")
    lim = (0, 3500, 1.5) if crowd else (25000, 60000 if "crappy_v" in path or "saige_v" in path else 55000 if "bela" in os.path.basename(path) else 45000, 12)
    size = len(d) / 1e6
    if not lim[0] <= tri <= lim[1] or size > lim[2]: bad.append("budget")
    if crowd and len(bones) >= 24: bad.append("too many bones")
    print(f"{os.path.basename(path):14} {tri:6} triangles {size:5.2f} MB {len(bones):3} bones  height {high:.3f}  {' '.join(names)}  {'BAD: ' + '; '.join(bad) if bad else 'ok'}")
    return not bad


if __name__ == "__main__":
    f = sorted(os.path.join(a, x) for a in sys.argv[1:] if os.path.isdir(a) for x in os.listdir(a) if x.endswith(".glb")) + [a for a in sys.argv[1:] if a.endswith(".glb")]
    sys.exit(0 if all([check(p) for p in f]) else 1)
