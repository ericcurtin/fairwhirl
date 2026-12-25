# SPDX-License-Identifier: Apache-2.0
"""Minimal GLB writer. Textures are referenced by relative path, so variants share them."""
import json, struct
import numpy as np


class Glb:
    def __init__(s):
        s.bin, s.views, s.acc = bytearray(), [], []
        s.j = dict(asset=dict(version="2.0", generator="fairwhirl tools/nature"), scene=0, scenes=[dict(nodes=[])],
                   nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[dict(magFilter=9729, minFilter=9987)])

    def view(s, b, target=None):
        while len(s.bin) % 4:
            s.bin += b"\0"
        v = dict(buffer=0, byteOffset=len(s.bin), byteLength=len(b))
        if target:
            v["target"] = target
        s.bin += b
        s.views.append(v)
        return len(s.views) - 1

    def attr(s, a, typ, ct, norm=False, target=34962, mm=False):
        d = dict(bufferView=s.view(a.tobytes(), target), componentType=ct, count=len(a), type=typ)
        if norm:
            d["normalized"] = True
        if mm:
            d.update(min=a.min(0).tolist(), max=a.max(0).tolist())
        s.acc.append(d)
        return len(s.acc) - 1

    def texture(s, uri=None, data=None, mime="image/jpeg"):
        im = dict(uri=uri) if uri else dict(bufferView=s.view(data), mimeType=mime)
        if im not in s.j["images"]:
            s.j["images"].append(im)
            s.j["textures"].append(dict(source=len(s.j["images"]) - 1, sampler=0))
        return s.j["images"].index(im)

    def material(s, name, color, normal=None, mr=None, rough=0.9, cut=None, two=False):
        p = dict(baseColorTexture=dict(index=color), metallicFactor=0.0, roughnessFactor=rough)
        if mr is not None:
            p["metallicRoughnessTexture"] = dict(index=mr)
        m = dict(name=name, pbrMetallicRoughness=p)
        if normal is not None:
            m["normalTexture"] = dict(index=normal)
        if cut is not None:
            m.update(alphaMode="MASK", alphaCutoff=cut)
        if two:
            m["doubleSided"] = True
        s.j["materials"].append(m)
        return len(s.j["materials"]) - 1

    def mesh(s, name, prims):
        """prims: list of (material, dict(v, n, uv, c, f))"""
        ps = []
        for mat, m in prims:
            if m is None or len(m["f"]) == 0:
                continue
            at = dict(POSITION=s.attr(m["v"].astype("<f4"), "VEC3", 5126, mm=True), NORMAL=s.attr(m["n"].astype("<f4"), "VEC3", 5126),
                      TEXCOORD_0=s.attr(m["uv"].astype("<f4"), "VEC2", 5126))
            if m.get("c") is not None:
                c = np.column_stack([m["c"], np.ones(len(m["c"]))])
                at["COLOR_0"] = s.attr((np.clip(c, 0, 1) * 255 + 0.5).astype("u1"), "VEC4", 5121, True)
            f = m["f"].astype("<u4").ravel()
            i = s.attr(f.astype("<u2"), "SCALAR", 5123, target=34963) if len(m["v"]) < 65535 else s.attr(f, "SCALAR", 5125, target=34963)
            ps.append(dict(attributes=at, indices=i, material=mat))
        s.j["meshes"].append(dict(name=name, primitives=ps))
        s.j["nodes"].append(dict(name=name, mesh=len(s.j["meshes"]) - 1))
        s.j["scenes"][0]["nodes"].append(len(s.j["nodes"]) - 1)

    def save(s, p):
        while len(s.bin) % 4:
            s.bin += b"\0"
        j = dict(s.j, buffers=[dict(byteLength=len(s.bin))], bufferViews=s.views, accessors=s.acc)
        t = json.dumps({k: v for k, v in j.items() if v != []}, separators=(",", ":")).encode()
        t += b" " * (-len(t) % 4)
        with open(p, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(s.bin)))
            f.write(struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(s.bin), b"BIN\0") + bytes(s.bin))
