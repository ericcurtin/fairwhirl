# SPDX-License-Identifier: Apache-2.0
"""Small helpers around Blender: meshes in, renders out."""
import math
import bpy, numpy as np
from mathutils import Matrix, Vector

TO_BL = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)  # +Y up to +Z up


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def mesh(name, v, f, uv=None, mat=None, smooth=True):
    """uv is per face corner, in face order."""
    m = bpy.data.meshes.new(name)
    m.from_pydata((np.asarray(v) @ TO_BL.T).tolist(), [], [list(map(int, q)) for q in f])
    if uv is not None:
        l = m.uv_layers.new(name="UVMap")
        l.data.foreach_set("uv", np.asarray(uv, float).ravel())
    if smooth:
        m.polygons.foreach_set("use_smooth", [True] * len(m.polygons))
    m.update()
    o = bpy.data.objects.new(name, m)
    bpy.context.scene.collection.objects.link(o)
    if mat:
        m.materials.append(mat)
    return o


def flat_mat(name, col, rough=.6):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*col, 1)
    b.inputs["Roughness"].default_value = rough
    return m


def stage(engine="CYCLES", samples=24, size=(900, 900), ground=True):
    sc = bpy.context.scene
    sc.render.engine = engine
    if engine == "CYCLES":
        sc.cycles.samples = samples
        sc.cycles.use_denoising = False
        sc.cycles.device = "CPU"
        sc.cycles.max_bounces = 4
        sc.cycles.transparent_max_bounces = 16
    sc.render.resolution_x, sc.render.resolution_y = size
    sc.render.resolution_percentage = 100
    sc.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (.62, .74, .95, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = .55
    l = bpy.data.lights.new("sun", "SUN"); l.energy = 3.4; l.angle = .02; l.color = (1, .95, .86)
    o = bpy.data.objects.new("sun", l); sc.collection.objects.link(o)
    o.rotation_euler = Vector((-.45, 1.0, -1.05)).to_track_quat("-Z", "Y").to_euler()
    if ground:
        g = mesh("ground", [(-9, 0, -9), (-9, 0, 9), (9, 0, 9), (9, 0, -9)], [(0, 1, 2, 3)], mat=flat_mat("ground", (.16, .3, .07), .9))
    c = bpy.data.cameras.new("cam"); co = bpy.data.objects.new("cam", c)
    sc.collection.objects.link(co); sc.camera = co


def shot(path, at, yaw=0, pitch=5, dist=3, lens=60):
    """at in game axes. yaw 0 looks at the front, 90 at the character's left side."""
    sc, c = bpy.context.scene, bpy.context.scene.camera
    a, p = math.radians(yaw), math.radians(pitch)
    at = np.asarray(at, float)
    e = at + dist * np.array([math.sin(a) * math.cos(p), math.sin(p), math.cos(a) * math.cos(p)])
    c.data.lens = lens
    c.location = Vector(TO_BL @ e)
    c.rotation_euler = Vector(TO_BL @ (at - e)).to_track_quat("-Z", "Y").to_euler()
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)


def decimate(v, F, uv, ratio, keep=None, sym=False):
    """Fewer triangles, uvs kept. keep: vertices to leave alone (0..1)."""
    o = mesh("_dec", v, F, np.concatenate([np.asarray(u) for u in uv]))
    m = o.modifiers.new("d", "DECIMATE"); m.ratio = ratio; m.use_collapse_triangulate = True
    if sym: m.use_symmetry, m.symmetry_axis = True, "X"
    if keep is not None:
        g = o.vertex_groups.new(name="k")
        for i, w in enumerate(keep): g.add([i], float(1 - w), "REPLACE")
        m.vertex_group = "k"; m.vertex_group_factor = 1.0
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); q = e.to_mesh()
    V = np.empty(len(q.vertices) * 3); q.vertices.foreach_get("co", V)
    G = [list(p.vertices) for p in q.polygons]
    U = np.empty(len(q.loops) * 2); q.uv_layers[0].data.foreach_get("uv", U); U = U.reshape(-1, 2)
    e.to_mesh_clear(); bpy.data.objects.remove(o)
    out, k = [], 0
    for f in G: out.append(U[k:k + len(f)].copy()); k += len(f)
    return V.reshape(-1, 3) @ TO_BL, G, out
