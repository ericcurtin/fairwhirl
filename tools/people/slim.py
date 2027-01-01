# SPDX-License-Identifier: Apache-2.0
"""Makes a finished GLB smaller without a visible change. Usage: slim.py <file>...
Face shapes only keep the points that move, and joint weights are stored in 16 bits."""
import json, os, struct, sys
import numpy as np

TYPE = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
MOVE, TURN = 4e-5, .02


def slim(path):
    d = open(path, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; js = json.loads(d[20:20 + n]); old = d[28 + n:]
    acc, views = js["accessors"], js["bufferViews"]; out, new = bytearray(), []

    def put(b, **k):
        out.extend(b"\0" * (-len(out) % 4)); new.append(dict(buffer=0, byteOffset=len(out), byteLength=len(b), **k)); out.extend(b); return len(new) - 1

    def read(a):
        v = views[a["bufferView"]]; t, w = np.dtype(TYPE[a["componentType"]]), WIDE[a["type"]]; o = v.get("byteOffset", 0) + a.get("byteOffset", 0); s = v.get("byteStride", t.itemsize * w)
        if s == t.itemsize * w: return np.frombuffer(old, t, a["count"] * w, o).reshape(-1, w)
        return np.stack([np.frombuffer(old, t, w, o + i * s) for i in range(a["count"])])
    if any("sparse" in a for a in acc): return
    morph, weight = {}, set()
    for m in js["meshes"]:
        for p in m["primitives"]:
            for t in p.get("targets", []): morph.update({i: MOVE if k == "POSITION" else TURN for k, i in t.items()})
            weight |= {i for k, i in p["attributes"].items() if k.startswith("WEIGHTS")}
    for i, a in enumerate(acc):
        if "bufferView" not in a: continue
        x = read(a); a.pop("byteOffset", None)
        if i in morph:
            k = np.nonzero(np.abs(x).max(1) > morph[i])[0]
            if len(k) < .7 * len(x):
                del a["bufferView"]
                if len(k):
                    v = x[k]; a["sparse"] = dict(count=len(k), indices=dict(bufferView=put(k.astype(np.uint16 if len(x) < 65536 else np.uint32).tobytes()), componentType=5123 if len(x) < 65536 else 5125), values=dict(bufferView=put(v.tobytes())))
                    if "min" in a: a["min"], a["max"] = np.minimum(v.min(0), 0).tolist(), np.maximum(v.max(0), 0).tolist()
                elif "min" in a: a["min"] = a["max"] = [0.0] * 3
                continue
        if i in weight and a["componentType"] == 5126:
            w = np.round(x / np.maximum(x.sum(1, keepdims=True), 1e-9) * 65535).astype(np.int64); w[np.arange(len(w)), w.argmax(1)] += 65535 - w.sum(1)
            x = w.astype(np.uint16); a.update(componentType=5123, normalized=True); a.pop("min", None); a.pop("max", None)
        v = views[a["bufferView"]]; a["bufferView"] = put(x.tobytes(), **({"target": v["target"]} if "target" in v else {}))
    for im in js.get("images", []): v = views[im["bufferView"]]; o = v.get("byteOffset", 0); im["bufferView"] = put(old[o:o + v["byteLength"]])
    js["bufferViews"] = new; js["buffers"] = [dict(byteLength=len(out))]; j = json.dumps(js, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4); out.extend(b"\0" * (-len(out) % 4))
    with open(path, "wb") as f: f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(out)) + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(out), 0x004E4942) + out)
    print("SLIM", os.path.basename(path), f"{len(d) / 1e6:.2f} -> {os.path.getsize(path) / 1e6:.2f} MB")


for p in sys.argv[1:]:
    if os.path.exists(p): slim(p)
