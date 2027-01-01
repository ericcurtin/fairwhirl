# SPDX-License-Identifier: Apache-2.0
"""Puts parts and skeleton into Blender, writes the GLB and fixes its material flags."""
import json, os, struct
import bpy, numpy as np
from mathutils import Vector
import bl
from paint import save


def material(name, m, tmp):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Roughness"].default_value = m["rough"] if np.isscalar(m.get("rough", .8)) else 1
    b.inputs["Metallic"].default_value = 0

    def tex(path, data=False):
        t = nt.nodes.new("ShaderNodeTexImage"); t.image = bpy.data.images.load(path)
        if data: t.image.colorspace_settings.name = "Non-Color"
        return t
    c = m["color"]
    if "alpha" in m:
        a = m["alpha"]
        # spread the colour under the cut-out so mip levels do not pick up black
        p = save(np.dstack([c, a]), f"{tmp}/{name}.png")
        t = tex(p); nt.links.new(t.outputs["Alpha"], b.inputs["Alpha"])
    else:
        t = tex(save(c, f"{tmp}/{name}.jpg", m.get("q", 88)))
    nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
    if m.get("shine") is not None:    # how rough each place is, in the green channel
        t = tex(save(np.stack([0 * m["shine"], m["shine"], 0 * m["shine"]], -1), f"{tmp}/{name}_r.jpg", 88), True); q = nt.nodes.new("ShaderNodeSeparateColor"); nt.links.new(t.outputs["Color"], q.inputs["Color"])
        nt.links.new(q.outputs["Green"], b.inputs["Roughness"]); nt.links.new(q.outputs["Blue"], b.inputs["Metallic"])
    if m.get("normal") is not None:
        t = tex(save(m["normal"], f"{tmp}/{name}_n.jpg", m.get("nq", 90)), True)
        n = nt.nodes.new("ShaderNodeNormalMap"); n.inputs["Strength"].default_value = m.get("normal_k", 1)
        nt.links.new(t.outputs["Color"], n.inputs["Color"]); nt.links.new(n.outputs["Normal"], b.inputs["Normal"])
    return mat


def armature(bones):
    a = bpy.data.armatures.new("rig"); o = bpy.data.objects.new("rig", a)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.mode_set(mode="EDIT")
    for n, b in bones.items():
        e = a.edit_bones.new(n)
        e.head, e.tail = bl.TO_BL @ b["head"], bl.TO_BL @ b["tail"]
        # local Z looks forward (fingers: away from the palm), so bends are turns about local X
        e.align_roll(Vector(bl.TO_BL @ np.asarray(b.get("z", (0, 0, 1)), float)))
        if b["parent"]: e.parent = a.edit_bones[b["parent"]]
    bpy.ops.object.mode_set(mode="OBJECT")
    return o


def limit(W, k=4):
    W = W.copy()
    if W.shape[1] > k:
        i = np.argpartition(-W, k - 1, 1)[:, k:]
        np.put_along_axis(W, i, 0, 1)
    W[W < .004] = 0
    return W / np.maximum(W.sum(1, keepdims=True), 1e-9)


def write(parts, bones, path, tmp, info=None):
    os.makedirs(tmp, exist_ok=True)
    bl.clear()
    rig = armature(bones)
    names = list(bones)
    mats = {}
    for p in parts:
        k = p.mat.get("name", p.name)
        if k not in mats: mats[k] = material(k, p.mat, tmp)
        o = bl.mesh(p.name, p.v, p.F, np.concatenate([np.asarray(u) for u in p.uv]), mats[k])
        if p.mat.get("flat"):
            o.data.polygons.foreach_set("use_smooth", [False] * len(o.data.polygons))
        if getattr(p, "n", None) is not None:
            o.data.normals_split_custom_set_from_vertices((p.n @ bl.TO_BL.T).tolist())
        if getattr(p, "tint", None) is not None:
            c = o.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT"); c.data.foreach_set("color", np.c_[np.repeat(p.tint[:, None], 3, 1), np.ones(len(p.v))].astype(np.float32).ravel())
        W = limit(p.W)
        for j, n in enumerate(names):
            i = np.nonzero(W[:, j])[0]
            if len(i):
                g = o.vertex_groups.new(name=n)
                for q in i: g.add([int(q)], float(W[q, j]), "REPLACE")
        if p.morphs:
            o.shape_key_add(name="Basis")
            for m, d in p.morphs.items():
                s = o.shape_key_add(name=m)
                s.data.foreach_set("co", ((p.v + d) @ bl.TO_BL.T).astype(np.float32).ravel())
        o.parent = rig
        x = o.modifiers.new("skin", "ARMATURE"); x.object = rig
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_animations=False,
                              export_vertex_color="ACTIVE", export_morph=True, export_morph_normal=True, export_skins=True, export_influence_nb=4,
                              export_image_format="AUTO", export_apply=False, export_all_influences=False, export_def_bones=False,
                              export_rest_position_armature=True)
    fix(path, {p.mat.get("name", p.name): p.mat for p in parts}, info)


def load_glb(path):
    d = open(path, "rb").read()
    n = struct.unpack("<I", d[12:16])[0]
    return json.loads(d[20:20 + n]), d[20 + n + 8:]


def save_glb(path, js, bin_):
    j = json.dumps(js, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
    bin_ += b"\0" * (-len(bin_) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(bin_)) + struct.pack("<II", len(j), 0x4E4F534A) + j
                + struct.pack("<II", len(bin_), 0x004E4942) + bin_)


def fix(path, mats, info):
    js, b = load_glb(path)
    for m in js.get("materials", []):
        s = mats[m["name"]]
        m["doubleSided"] = bool(s.get("double"))
        m.pop("alphaMode", None); m.pop("alphaCutoff", None)
        if "alpha" in s:
            m["alphaMode"], m["alphaCutoff"] = "MASK", s.get("cut", .4)
        if s.get("clear"): m["alphaMode"] = "BLEND"; m.pop("alphaCutoff"); m["extensions"] = {"KHR_materials_unlit": {}}; js["extensionsUsed"] = sorted({*js.get("extensionsUsed", []), "KHR_materials_unlit"})
        p = m["pbrMetallicRoughness"]
        p["metallicFactor"] = float(s.get("metal", 0)); p["roughnessFactor"] = float(s.get("rough", .8))
        if s.get("shine") is not None: p["metallicFactor"], p["roughnessFactor"] = 0.0 if s.get("fair") else 1.0, 1.0    # nothing on it is metal: the factor tells the game which light suits the skin
    js["asset"]["generator"] = "fairwhirl tools/people"
    if info: js["asset"]["extras"] = info
    save_glb(path, js, b)
