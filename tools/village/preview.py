# SPDX-License-Identifier: Apache-2.0
"""Renders GLB files for review. Usage: blender -b -P preview.py -- <out.png> <W> <H> <samples> <az> <el> <zoom> file.glb[@x,z,rot] ..."""
import sys, math, os
import bpy, addon_utils
from mathutils import Vector as V
A = sys.argv[sys.argv.index("--") + 1:]; out, W, H, SP, az, el, zoom = A[0], int(A[1]), int(A[2]), int(A[3]), float(A[4]), float(A[5]), float(A[6]); files = A[7:]
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
addon_utils.enable("cycles"); s = bpy.context.scene; s.render.engine = "CYCLES"; s.cycles.samples = SP; s.cycles.use_denoising = False; s.cycles.max_bounces = 5; s.cycles.transparent_max_bounces = 12
lo, hi = V((1e9,) * 3), V((-1e9,) * 3); cur = 0.0
for f in files:
    f, _, pos = f.partition("@"); only = None
    if "#" in f: f, only = f.split("#")
    before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=f); new = [o for o in bpy.data.objects if o not in before]
    if only:
        for o in [o for o in new if o.name.split(".")[0] != only and not any(p.name.split(".")[0] == only for p in iter_parents(o))] if False else [o for o in new if o.name.split(".")[0] != only]: bpy.data.objects.remove(o)
        new = [o for o in new if o.name in bpy.data.objects] if False else [o for o in bpy.data.objects if o not in before]
    bpy.context.view_layer.update(); ms = [o for o in new if o.type == "MESH"]; pts = [o.matrix_world @ V(c) for o in ms for c in o.bound_box]; a = V([min(p[i] for p in pts) for i in range(3)]); b = V([max(p[i] for p in pts) for i in range(3)])
    e = bpy.data.objects.new("r", None); s.collection.objects.link(e)
    for o in new:
        if not o.parent: o.parent = e
    if os.environ.get('TILT'): e.rotation_euler.x = math.radians(float(os.environ['TILT']))
    if pos: q = [float(v) for v in pos.split(",")]; e.location = (q[0], -q[1], 0); e.rotation_euler.z = math.radians(q[2] if len(q) > 2 else 0)
    elif len(files) > 1: e.location.x = cur - a.x; cur += (b.x - a.x) * 1.08 + .02 * (b.z - a.z)
    bpy.context.view_layer.update()
    for p in (o.matrix_world @ V(c) for o in ms for c in o.bound_box):
        for i in range(3): lo[i] = min(lo[i], p[i]); hi[i] = max(hi[i], p[i])
    for m in bpy.data.materials:                        # show the baked occlusion as well
        if not m.use_nodes or m.get("done"): continue
        m["done"] = 1; p = m.node_tree.nodes.get("Principled BSDF")
        if m.use_backface_culling:                      # show what a culling renderer shows
            nt = m.node_tree; o = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL"); b = o.inputs[0].links[0].from_socket; g = nt.nodes.new("ShaderNodeNewGeometry"); tr = nt.nodes.new("ShaderNodeEmission" if os.environ.get("BACK") else "ShaderNodeBsdfTransparent"); tr.inputs[0].default_value = (1, 0, 1, 1) if os.environ.get("BACK") else (1, 1, 1, 1); mx = nt.nodes.new("ShaderNodeMixShader"); nt.links.new(g.outputs["Backfacing"], mx.inputs[0]); nt.links.new(b, mx.inputs[1]); nt.links.new(tr.outputs[0], mx.inputs[2]); nt.links.new(mx.outputs[0], o.inputs[0])
        if p and p.inputs["Base Color"].is_linked and not os.environ.get("NOAO"):
            nt = m.node_tree; l = p.inputs["Base Color"].links[0].from_socket; vc = nt.nodes.new("ShaderNodeVertexColor"); mx = nt.nodes.new("ShaderNodeMix"); mx.data_type = "RGBA"; mx.blend_type = "MULTIPLY"; mx.inputs[0].default_value = .35; nt.links.new(l, mx.inputs[6]); nt.links.new(vc.outputs[0], mx.inputs[7]); nt.links.new(mx.outputs[2], p.inputs["Base Color"])
if os.environ.get("LO"): lo.z = max(lo.z, 0)
r = (hi - lo).length / 2; c = (lo + hi) / 2
if not os.environ.get("NOGROUND"):
    bpy.ops.mesh.primitive_plane_add(size=r * 40, location=(c.x, c.y, float(os.environ.get("GZ", 0)))); g = bpy.data.materials.new("gr"); g.use_nodes = True; col = [float(v) for v in os.environ.get("GCOL", ".34,.36,.2").split(",")]; g.node_tree.nodes["Principled BSDF"].inputs[0].default_value = (*col, 1); g.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .95; bpy.context.object.data.materials.append(g)
w = bpy.data.worlds.new("w"); s.world = w; w.use_nodes = True; nt = w.node_tree; sd = V((-.5, -.6, .7)).normalized(); tc = nt.nodes.new("ShaderNodeTexCoord"); sx = nt.nodes.new("ShaderNodeSeparateXYZ"); rp = nt.nodes.new("ShaderNodeValToRGB"); nt.links.new(tc.outputs["Generated"], sx.inputs[0]); nt.links.new(sx.outputs[2], rp.inputs[0]); nt.links.new(rp.outputs[0], nt.nodes["Background"].inputs[0])
e0, e1 = rp.color_ramp.elements; e0.color = (.62, .8, .95, 1); e1.position = .6; e1.color = (.13, .36, .82, 1); nt.nodes["Background"].inputs[1].default_value = .9
sun = bpy.data.lights.new("s", "SUN"); sun.energy = 4.6; sun.angle = .01; sun.color = (1, .95, .86); so = bpy.data.objects.new("s", sun); so.rotation_euler = sd.to_track_quat("Z", "Y").to_euler(); s.collection.objects.link(so)
cam = bpy.data.cameras.new("c"); cam.lens = float(os.environ.get("LENS", 50)); co = bpy.data.objects.new("c", cam); s.collection.objects.link(co); s.camera = co; cam.clip_end = 5000; cam.clip_start = .01
d = V((math.sin(math.radians(az)) * math.cos(math.radians(el)), -math.cos(math.radians(az)) * math.cos(math.radians(el)), math.sin(math.radians(el)))); fov = 2 * math.atan(18 / cam.lens); t = os.environ.get("AT")
if t: c = V([float(v) for v in t.split(",")]); c = V((c.x, -c.z, c.y))
co.location = c + d * r / math.sin(fov / 2 * H / W * 1.15 if W > H else fov / 2) / zoom
if os.environ.get("DIST"): co.location = c + d * float(os.environ["DIST"])            # metres from the middle
co.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
s.view_settings.view_transform = "AgX" if os.environ.get("AGX") else "Standard"; s.view_settings.exposure = float(os.environ.get("EXP", 0)); s.render.resolution_x, s.render.resolution_y = W, H; s.render.filepath = out; s.render.image_settings.file_format = "PNG"; bpy.ops.render.render(write_still=True)
