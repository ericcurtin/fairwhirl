# SPDX-License-Identifier: Apache-2.0
"""Moves the pictures embedded in a folder of GLBs into tex/, one file each, and merges equal materials.

Usage: share.py <folder with finished GLBs> <staging folder> [picture=longest side ...]
       share.py --swap <staging folder> <live folder>      exchanges the two in one step
"""
import ctypes, hashlib, io, json, os, shutil, struct, sys

EXT = {"image/jpeg": ".jpg", "image/png": ".png"}
SIZE = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

def read(path):
    b = open(path, "rb").read(); magic, version, size = struct.unpack_from("<4sII", b)
    assert magic == b"glTF" and version == 2 and size == len(b), path
    n = struct.unpack_from("<I", b, 12)[0]; j = json.loads(b[20:20 + n]); at = 20 + n
    return j, b[at + 8:at + 8 + struct.unpack_from("<I", b, at)[0]] if at < len(b) else b""

def write(path, j, data):
    data += b"\0" * (-len(data) % 4); j["buffers"] = [{"byteLength": len(data)}]
    t = json.dumps(j, separators=(",", ":")).encode(); t += b" " * (-len(t) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(data)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(data), b"BIN\0") + data)

def view(j, data, i):
    v = j["bufferViews"][i]; o = v.get("byteOffset", 0); return data[o:o + v["byteLength"]]

def values(j, data, i):
    """Raw bytes of an accessor, tightly packed."""
    a = j["accessors"][i]; v = j["bufferViews"][a["bufferView"]]; w = SIZE[a["componentType"]] * WIDE[a["type"]]; step = v.get("byteStride", w); o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return data[o:o + w * a["count"]] if step == w else b"".join(data[o + k * step:o + k * step + w] for k in range(a["count"]))

def shrink(data, mime, longest):
    from PIL import Image
    im = Image.open(io.BytesIO(data)); k = longest / max(im.size)
    if k >= 1: return data
    im = im.resize([max(1, round(s * k)) for s in im.size], Image.BOX); out = io.BytesIO()
    im.save(out, "PNG", optimize=True) if mime == "image/png" else im.save(out, "JPEG", quality=92, subsampling=0)
    return out.getvalue()

def equal_materials(j):
    """Points primitives at the first of several materials that differ in name only."""
    first, to = {}, []
    for i, m in enumerate(j.get("materials", [])): to.append(first.setdefault(json.dumps({k: v for k, v in m.items() if k != "name"}, sort_keys=True), i))
    keep = sorted(set(to)); new = {o: n for n, o in enumerate(keep)}
    for m in j["meshes"]:
        for p in m["primitives"]:
            if "material" in p: p["material"] = new[to[p["material"]]]
    if keep: j["materials"] = [j["materials"][i] for i in keep]
    return len(to) - len(keep)

def convert(src, out, pics, limits):
    j, data = read(src); chunks = []; views = []
    def put(b, **k):
        o = sum(map(len, chunks)); chunks.append(b + b"\0" * (-len(b) % 4)); views.append({"buffer": 0, "byteOffset": o, "byteLength": len(b), **k}); return len(views) - 1
    for im in j.get("images", []):
        b = view(j, data, im["bufferView"]); mime = im["mimeType"]; name = im["name"].removesuffix("_s"); h = hashlib.sha256(b).hexdigest()
        if pics.setdefault(name, (h, mime, b))[0] != h: raise SystemExit(f"{src}: a second, different picture named {name}")
        im.clear(); im.update(name=name, uri=f"tex/{name}{EXT[mime]}")
    merged = equal_materials(j); acc = []
    for m in j["meshes"]:
        groups = {}
        for p in m["primitives"]:
            assert p.get("mode", 4) == 4 and "targets" not in p, src
            groups.setdefault((p.get("material"), tuple((k, j["accessors"][a]["componentType"], j["accessors"][a]["type"], j["accessors"][a].get("normalized", False)) for k, a in sorted(p["attributes"].items()))), []).append(p)
        prims = []
        for (mat, attrs), ps in groups.items():
            q = {"attributes": {}}; at = 0; idx = []
            for k in ps[0]["attributes"]:
                A = [j["accessors"][p["attributes"][k]] for p in ps]; a = {**A[0], "count": sum(x["count"] for x in A), "bufferView": put(b"".join(values(j, data, p["attributes"][k]) for p in ps), target=34962)}; a.pop("byteOffset", None)
                if "min" in a: a["min"] = [min(c) for c in zip(*(x["min"] for x in A))]; a["max"] = [max(c) for c in zip(*(x["max"] for x in A))]
                acc.append(a); q["attributes"][k] = len(acc) - 1
            for p in ps:
                a = j["accessors"][p["indices"]]; idx += [at + v for v in struct.unpack(f"<{a['count']}{ {5121: 'B', 5123: 'H', 5125: 'I'}[a['componentType']]}", values(j, data, p["indices"]))]; at += j["accessors"][p["attributes"]["POSITION"]]["count"]
            wide = at > 65535; acc.append({"bufferView": put(struct.pack(f"<{len(idx)}{'I' if wide else 'H'}", *idx), target=34963), "componentType": 5125 if wide else 5123, "count": len(idx), "type": "SCALAR"}); q["indices"] = len(acc) - 1
            if mat is not None: q["material"] = mat
            prims.append(q)
        m["primitives"] = prims
    assert not j.get("skins") and not j.get("animations"), src
    j["accessors"], j["bufferViews"] = acc, views; write(os.path.join(out, os.path.basename(src)), j, b"".join(chunks)); return merged

def main(src, out, *limits):
    limits = {k: int(v) for k, v in (l.split("=") for l in limits)}; pics = {}
    shutil.rmtree(out, ignore_errors=True); os.makedirs(out + "/tex")
    for f in sorted(os.listdir(src)):
        if f.endswith(".glb"):
            n = convert(os.path.join(src, f), out, pics, limits)
            if n: print(f"{f}: {n} equal materials merged")
    assert set(limits) <= set(pics), "size given for an unknown picture"
    for name, (_, mime, b) in sorted(pics.items()):
        with open(f"{out}/tex/{name}{EXT[mime]}", "wb") as f: f.write(shrink(b, mime, limits[name]) if name in limits else b)
    print(f"{len(pics)} pictures")

def swap(new, live):
    if not os.path.exists(live): return os.rename(new, live)
    if ctypes.CDLL(None, use_errno=True).renameat2(-100, os.fsencode(new), -100, os.fsencode(live), 2): raise OSError(ctypes.get_errno(), "exchange failed")

if __name__ == "__main__":
    swap(*sys.argv[2:]) if sys.argv[1] == "--swap" else main(*sys.argv[1:])
