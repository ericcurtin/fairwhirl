# SPDX-License-Identifier: Apache-2.0
"""Blender: far-distance pictures of every tree, two views each, into plants/impostors.png and impostors_n.png.
blender -b -P impostors.py"""
import json, math, os, sys
import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import OUT, TMP, save, srgb

N, C, SS = 2048, 256, 768


def material(m, normal):
    """Unlit colour times occlusion, or the crown normal in card space."""
    t = m.node_tree
    img = next(n for n in t.nodes if n.type == "TEX_IMAGE" and "_n." not in n.image.filepath)
    out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
    new, L = t.nodes.new, t.links.new
    e, tp, mx, gt = new("ShaderNodeEmission"), new("ShaderNodeBsdfTransparent"), new("ShaderNodeMixShader"), new("ShaderNodeMath")
    gt.operation = "GREATER_THAN"
    gt.inputs[1].default_value = 0.45
    if normal:
        g, k, s, mad = new("ShaderNodeNewGeometry"), new("ShaderNodeMath"), new("ShaderNodeVectorMath"), new("ShaderNodeVectorMath")
        k.operation, s.operation, mad.operation = "MULTIPLY_ADD", "SCALE", "MULTIPLY_ADD"
        k.inputs[1].default_value, k.inputs[2].default_value = -2, 1
        mad.inputs[1].default_value = (0.5, 0.5, 0.5)
        mad.inputs[2].default_value = (0.5, 0.5, 0.5)
        vt = new("ShaderNodeVectorTransform")
        vt.vector_type, vt.convert_from, vt.convert_to = "NORMAL", "WORLD", "CAMERA"
        L(g.outputs["Backfacing"], k.inputs[0]); L(g.outputs["Normal"], s.inputs[0]); L(k.outputs[0], s.inputs["Scale"])
        L(s.outputs[0], vt.inputs[0]); L(vt.outputs[0], mad.inputs[0]); L(mad.outputs[0], e.inputs[0])
    else:
        a, p, r, v = new("ShaderNodeVertexColor"), new("ShaderNodeSeparateColor"), new("ShaderNodeMapRange"), new("ShaderNodeVectorMath")
        a.layer_name = "Color"
        r.inputs["To Min"].default_value = 0.22
        v.operation = "SCALE"
        L(a.outputs[0], p.inputs[0]); L(p.outputs[2], r.inputs[0]); L(img.outputs[0], v.inputs[0]); L(r.outputs[0], v.inputs["Scale"]); L(v.outputs[0], e.inputs[0])
    if m.name.startswith("leaves"):
        L(img.outputs[1], gt.inputs[0]); L(gt.outputs[0], mx.inputs[0])
    else:
        mx.inputs[0].default_value = 1
    L(tp.outputs[0], mx.inputs[1]); L(e.outputs[0], mx.inputs[2]); L(mx.outputs[0], out.inputs[0])


def shot(s, w, h):
    s.render.resolution_x, s.render.resolution_y = w, h
    s.render.filepath = f"{TMP}/imp.exr"
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(s.render.filepath)
    p = np.empty(w * h * 4, np.float32)
    im.pixels.foreach_get(p)
    bpy.data.images.remove(im)
    return p.reshape(h, w, 4)[::-1]


def fit(a):
    """Area resize to one cell, premultiplied."""
    from PIL import Image
    return np.stack([np.asarray(Image.fromarray(a[..., k]).resize((C, C), Image.BOX)) for k in range(a.shape[2])], -1)


def main(names=None, book="plants", sheet="impostors"):
    J = json.load(open(f"{OUT}/plants/{book}.json"))
    I = J["plants"]
    A, B = np.zeros((N, N, 4), np.float32), np.zeros((N, N, 4), np.float32)
    names = names or [n for n in I if I[n]["kind"] in ("tree", "palm")] + ["bougainvillea_a", "bougainvillea_b", "bush_a", "bush_b"]
    cell = 0
    for n in names:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        s = bpy.context.scene
        s.render.engine = "BLENDER_EEVEE_NEXT"
        s.eevee.taa_render_samples = 12
        if os.environ.get("CPU"):
            s.render.engine = "CYCLES"
            s.cycles.device = "CPU"
            s.cycles.samples, s.cycles.transparent_max_bounces, s.cycles.use_denoising = 12, 64, False
        s.render.film_transparent = True
        s.view_settings.view_transform = "Raw"
        s.render.image_settings.file_format = "OPEN_EXR"
        s.render.image_settings.color_mode = "RGBA"
        bpy.ops.import_scene.gltf(filepath=f"{OUT}/plants/{n}.glb")
        o = next(x for x in bpy.data.objects if x.name.startswith("lod0"))
        for x in list(bpy.data.objects):
            if x is not o:
                bpy.data.objects.remove(x)
        v = np.array([o.matrix_world @ q.co for q in o.data.vertices])
        top, rad = v[:, 2].max() + 0.05, np.hypot(v[:, 0], v[:, 1]).max() + 0.05
        cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
        cam.data.type = "ORTHO"
        cam.data.clip_end = 500
        s.collection.objects.link(cam)
        s.camera = cam
        w, h = (SS, max(64, round(SS * top / (2 * rad)))) if 2 * rad > top else (max(64, round(SS * 2 * rad / top)), SS)
        cam.data.ortho_scale = max(2 * rad, top)
        views = [[], []]
        for ps in (0, 1):
            for m in {x.material for x in o.material_slots}:
                material(m, ps == 1)
            for d in (0, 90):
                a = math.radians(d)
                # view 0 looks at the +Z side of the model, view 90 at its +X side
                cam.location = (100 * math.sin(a), -100 * math.cos(a), top / 2)
                cam.rotation_euler = (math.pi / 2, 0, a)
                views[ps].append(shot(s, w, h))
        I[n]["impostor"] = []
        for i, d in enumerate((0, 90)):
            x, y = cell % (N // C) * C, cell // (N // C) * C
            A[y:y + C, x:x + C], B[y:y + C, x:x + C] = fit(views[0][i]), fit(views[1][i])
            I[n]["impostor"].append(dict(view_deg=d, uv=[x / N, y / N, (x + C) / N, (y + C) / N], width=round(2 * float(rad), 3), height=round(float(top), 3)))
            cell += 1
        print("impostor", n, cell, flush=True)
    from scipy.ndimage import distance_transform_edt
    al = A[..., 3]
    dist, ix = distance_transform_edt(al < 0.5, return_indices=True)
    far = np.clip((dist - 6) / 4, 0, 1)[..., None]
    for X, name in ((A, sheet), (B, sheet + "_n")):
        c = (X[..., :3] / np.maximum(X[..., 3:], 1e-3))[ix[0], ix[1]]
        # a few pixels of spill are enough; flat beyond that packs small
        c = c * (1 - far) + np.array([0.08, 0.14, 0.03] if X is A else [0.5, 0.5, 1.0]) * far
        if X is A:
            save(f"{OUT}/plants/{name}.png", np.dstack([srgb(c), np.clip(al * 1.15, 0, 1)]))
        else:
            c = c * 2 - 1
            save(f"{OUT}/plants/{name}.png", c / np.maximum(np.linalg.norm(c, axis=2, keepdims=True), 1e-3) * 0.5 + 0.5)
    json.dump(J, open(f"{OUT}/plants/{book}.json", "w"), indent=1)
    return names, I


if __name__ == "__main__":
    main()
