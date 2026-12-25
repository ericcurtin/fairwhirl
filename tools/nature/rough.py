# SPDX-License-Identifier: Apache-2.0
"""Blender: bake a seamless long-grass texture from modelled blades seen from above.
blender -b -P rough.py   writes TMP/bake/rough.npz"""
import os, sys
import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cards import Mesh, hx, setup, unit
from common import TMP, fnoise

N = 2048


def shot(s, name):
    s.render.filepath = f"{TMP}/bake/{name}.exr"
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(s.render.filepath)
    p = np.empty(N * N * 4, np.float32)
    im.pixels.foreach_get(p)
    return p.reshape(N, N, 4)[::-1, :, :3]


def main():
    os.makedirs(f"{TMP}/bake", exist_ok=True)
    s, cam, mat = setup()
    r = np.random.default_rng(8)
    k = 15000
    P = np.column_stack([r.uniform(-1, 1, (k, 2)), r.uniform(-0.02, 0.05, k)])
    # blades lean in slowly turning tufts
    f = fnoise(256, 3.4, 5, 2, 30)
    i = ((P[:, :2] * 0.5 + 0.5) * 255).astype(int)
    a = (f[i[:, 1], i[:, 0]] - 0.5) * 16 + r.normal(0, 0.8, k)
    D = np.column_stack([np.cos(a), np.sin(a), r.uniform(0.35, 1.1, k)])
    S = np.column_stack([-np.sin(a), np.cos(a), np.zeros(k)])
    y = r.random(k)[:, None]
    c = hx("3f7a1e") * (1 - y) + hx("82b83a") * y
    dry = r.random(k) < 0.035
    c[dry] = hx("b7a85c")
    L, W = r.uniform(0.09, 0.19, k), r.uniform(0.0032, 0.0056, k)
    nrm = unit(np.cross(S, unit(D)) * -1 + r.normal(0, 0.15, (k, 3)))
    nrm[nrm[:, 2] < 0] *= -1
    m = Mesh()
    for ox in (-2, 0, 2):
        for oy in (-2, 0, 2):
            q = P + [ox, oy, 0]
            w = (np.abs(q[:, :2]) < 1.22).all(1)
            m.leaves(q[w], D[w], nrm[w], L[w], W[w], c[w] * 0.55, np.clip(c[w] * 1.25, 0, 1), "blade", 0.3, 0.45, rows=6)
    v, F, col = m.arrays()
    me = bpy.data.meshes.new("x")
    me.from_pydata(v.tolist(), [], F.tolist())
    at = me.attributes.new("col", "FLOAT_COLOR", "POINT")
    at.data.foreach_set("color", np.column_stack([col, np.ones(len(col))]).astype(np.float32).ravel())
    me.polygons.foreach_set("use_smooth", np.ones(len(F), bool))
    me.materials.append(mat)
    s.collection.objects.link(bpy.data.objects.new("x", me))
    b = bpy.data.meshes.new("soil")
    b.from_pydata([(-3, -3, -0.03), (3, -3, -0.03), (3, 3, -0.03), (-3, 3, -0.03)], [], [(0, 1, 2, 3)])
    a2 = b.attributes.new("col", "FLOAT_COLOR", "POINT")
    a2.data.foreach_set("color", np.tile(np.append(hx("35521c"), 1), 4).astype(np.float32))
    b.materials.append(mat)
    s.collection.objects.link(bpy.data.objects.new("soil", b))
    s.render.resolution_x = s.render.resolution_y = N
    s.cycles.samples = 20
    cam.data.ortho_scale = 2
    c = shot(s, "c")
    # second pass: normal in the colour, then height
    t = mat.node_tree
    out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
    g, e = t.nodes.new("ShaderNodeNewGeometry"), t.nodes.new("ShaderNodeEmission")
    mad = t.nodes.new("ShaderNodeVectorMath"); mad.operation = "MULTIPLY_ADD"
    mad.inputs[1].default_value = mad.inputs[2].default_value = (0.5, 0.5, 0.5)
    t.links.new(g.outputs["Normal"], mad.inputs[0]); t.links.new(mad.outputs[0], e.inputs[0]); t.links.new(e.outputs[0], out.inputs[0])
    s.cycles.samples = 8
    n = shot(s, "n") * 2 - 1
    t.links.new(g.outputs["Position"], mad.inputs[0])
    h = (shot(s, "h")[..., 2] - 0.5) * 2
    n[..., :2] *= 0.8
    n[..., 2] = np.maximum(n[..., 2], 0.25)
    n = n / np.linalg.norm(n, axis=2, keepdims=True) * 0.5 + 0.5
    lo, hi = np.percentile(h, [1, 99])
    h = np.clip((h - lo) / (hi - lo), 0, 1)
    np.savez(f"{TMP}/bake/rough.npz", c=c, n=n, h=h, ao=0.45 + 0.55 * h ** 0.7)
    print("rough baked", c.mean((0, 1)))


main()
