# SPDX-License-Identifier: Apache-2.0
"""Blender: thin out scanned CC0 rocks, tint them to limestone, keep the scan's own normal map.
blender -b -P boulders.py"""
import io, json, os, sys
import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from boulders_set import GROUP, SET
from common import OUT, SRC, lin, load, lum, srgb
from glb import Glb
from rocks import jpg, nrm

R = f"{OUT}/rocks"
TARGET = lin(np.array([217, 199, 162]) / 255)


def main():
    j = f"{R}/rocks.json"
    I = json.load(open(j)) if os.path.exists(j) else dict(rocks={})
    os.makedirs(R, exist_ok=True)
    for name, (m, side, *cnt) in SET.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=f"{SRC}/model/{m}/{m}.gltf")
        ob = [o for o in bpy.data.objects if o.type == "MESH"]
        for o in bpy.data.objects:
            o.select_set(o in ob)
        bpy.context.view_layer.objects.active = ob[0]
        if len(ob) > 1:
            bpy.ops.object.join()
        o = bpy.context.view_layer.objects.active
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.remove_doubles(threshold=0.0005)
        bpy.ops.object.mode_set(mode="OBJECT")
        prim = []
        total = sum(len(p.vertices) - 2 for p in o.data.polygons)
        for c in cnt:
            for x in o.modifiers[:]:
                o.modifiers.remove(x)
            d = o.modifiers.new("d", "DECIMATE")
            d.ratio = min(1, c / total)
            d.use_collapse_triangulate = True
            e = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
            me = e.to_mesh()
            me.calc_loop_triangles()
            n = len(me.loops)
            v = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", v)
            nn = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", nn)
            li = np.empty(n, int); me.loops.foreach_get("vertex_index", li)
            uv = np.empty(n * 2); me.uv_layers.active.data.foreach_get("uv", uv)
            f = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get("loops", f)
            v, nn = v.reshape(-1, 3)[li], nn.reshape(-1, 3)[li]
            uv = uv.reshape(-1, 2) * [1, -1] + [0, 1]
            key, idx, inv = np.unique(np.round(np.column_stack([v, nn, uv]), 5), axis=0, return_index=True, return_inverse=True)
            z = lambda a: np.column_stack([a[:, 0], a[:, 2], -a[:, 1]])
            prim.append(dict(v=z(v[idx]), n=nrm(z(nn[idx])), uv=uv[idx], f=inv.ravel()[f].reshape(-1, 3)))
            e.to_mesh_clear()
        a = prim[0]["v"]
        k = side / np.ptp(a, axis=0).max()
        mid = (a.max(0) + a.min(0)) / 2
        for p in prim:
            p["v"] = (p["v"] - [mid[0], a[:, 1].min(), mid[2]]) * k - [0, side * 0.04, 0]
        for p in prim if name in GROUP else []:
            V, NN, F = [], [], []
            for i, (x, z, k2, ry, rx) in enumerate(GROUP[name]):
                a, b, c, d = np.cos(ry), np.sin(ry), np.cos(rx), np.sin(rx)
                rot = np.array([[a, 0, b], [0, 1, 0], [-b, 0, a]]) @ np.array([[1, 0, 0], [0, c, -d], [0, d, c]])
                w = (p["v"] - [0, side * 0.25, 0]) @ rot.T * k2
                V.append(w - [0, w[:, 1].min() + 0.28 * k2 * side * 0.4, 0] + [x, 0, z]); NN.append(p["n"] @ rot.T); F.append(p["f"] + i * len(w))
            q = len(V)
            p.update(v=np.concatenate(V), n=np.concatenate(NN), uv=np.tile(p["uv"], (q, 1)), f=np.concatenate(F))
        t = f"{SRC}/model/{m}/textures/{m}"
        c = lin(load(f"{t}_diff_2k.jpg", 1024))
        l = np.maximum(lum(c), 0.004)
        mean = c.mean((0, 1))
        l = np.maximum(l, l.mean() * 0.15)
        c = TARGET * ((l / l.mean()) ** 0.62)[..., None] * (1 + (c / l[..., None] * l.mean() / mean - 1) * 0.22)
        c = np.minimum(c, 0.9)
        c *= TARGET / c.mean((0, 1))
        c[..., 1] = np.minimum(c[..., 1], c[..., 0] * 0.92)
        arm = load(f"{t}_arm_2k.jpg", 1024)
        arm[..., 2] = 0
        g = Glb()
        mt = g.material("rock", g.texture(data=jpg(srgb(c))), g.texture(data=jpg(load(f"{t}_nor_gl_2k.jpg", 1024), 88)), g.texture(data=jpg(arm, 80)), rough=1.0)
        g.j["materials"][mt]["occlusionTexture"] = dict(index=2)
        for i, p in enumerate(prim):
            g.mesh(f"lod{i}", [(mt, p)])
        g.save(f"{R}/{name}.glb")
        I["rocks"][name] = dict(file=f"rocks/{name}.glb", kind="group" if name in GROUP else "boulder", size=[round(float(x), 2) for x in np.ptp(prim[0]["v"], axis=0)], triangles=[len(p["f"]) for p in prim])
        print("rock", name, I["rocks"][name], flush=True)
    json.dump(I, open(j, "w"), indent=1)


main()
