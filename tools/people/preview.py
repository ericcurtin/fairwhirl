# SPDX-License-Identifier: Apache-2.0
"""Renders contact sheets from finished GLB files. blender -b -P preview.py -- out.png mode file.glb..."""
import math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, numpy as np
from mathutils import Matrix, Quaternion, Vector
import bl
from PIL import Image

ENG = os.environ.get("ENGINE", "BLENDER_EEVEE_NEXT")


def load(path):
    bl.clear()
    bpy.ops.import_scene.gltf(filepath=path)
    for o in [o for o in bpy.data.objects if o.name.startswith("Icosphere")]:
        bpy.data.objects.remove(o)
    return next(o for o in bpy.data.objects if o.type == "ARMATURE")


def bone_pos(rig, n):
    return bl.TO_BL.T @ np.array(rig.matrix_world @ rig.pose.bones[n].head)


def turn(rig, n, axis, deg):
    """Turns a bone about a world axis given in game axes."""
    p = rig.pose.bones.get(n)
    if not p: return
    bpy.context.view_layer.update()
    ax = Vector(bl.TO_BL @ np.asarray(axis, float))
    M = p.matrix.copy(); h = M.translation.copy()
    p.matrix = Matrix.Translation(h) @ Matrix.Rotation(math.radians(deg), 4, ax) @ Matrix.Translation(-h) @ M
    bpy.context.view_layer.update()


def aim(rig, n, d):
    """Points a bone along a direction in game axes."""
    p = rig.pose.bones[n]
    bpy.context.view_layer.update()
    a = (p.tail - p.head).normalized(); b = Vector(bl.TO_BL @ np.asarray(d, float)).normalized()
    q = a.rotation_difference(b); h = p.head.copy()
    p.matrix = Matrix.Translation(h) @ q.to_matrix().to_4x4() @ Matrix.Translation(-h) @ p.matrix
    bpy.context.view_layer.update()


def pose(rig, k):
    for p in rig.pose.bones: p.matrix_basis = Matrix()
    if k == "up":
        for s, g in (("l", 1), ("r", -1)):
            turn(rig, "clavicle_" + s, (0, 0, 1), g * 25)
            aim(rig, "upperarm_" + s, (g * .25, 1, .05)); aim(rig, "lowerarm_" + s, (g * .05, 1, .1))
    elif k == "grip":
        turn(rig, "pelvis", (1, 0, 0), 14); turn(rig, "spine_01", (1, 0, 0), 12); turn(rig, "spine_03", (1, 0, 0), 8)
        for s, g in (("l", 1), ("r", -1)):
            aim(rig, "thigh_" + s, (g * .12, -1, .28)); aim(rig, "calf_" + s, (g * .05, -1, -.25)); aim(rig, "foot_" + s, (g * .15, -.45, 1))
            aim(rig, "upperarm_" + s, (-g * .28, -1, .75)); aim(rig, "lowerarm_" + s, (-g * .42, -1, .55)); aim(rig, "hand_" + s, (-g * .1, -1, .5))
            for f in ("index", "middle", "ring", "pinky"):
                for i in (1, 2, 3): turn(rig, f"{f}_0{i}_{s}", (0, .3, 0), 0)
        turn(rig, "head", (1, 0, 0), 12)
    elif k == "twist":
        for b in ("spine_01", "spine_02", "spine_03"): turn(rig, b, (0, 1, 0), -17)
        turn(rig, "neck_01", (0, 1, 0), 20); turn(rig, "head", (0, 1, 0), 25)
        aim(rig, "upperarm_l", (-.75, .1, .6)); aim(rig, "lowerarm_l", (-.9, .55, -.1))
        aim(rig, "upperarm_r", (-.9, .1, -.2)); aim(rig, "lowerarm_r", (-.2, 1, -.2))
        turn(rig, "lowerarm_twist_l", (-.9, .55, -.1), 70)
    elif k == "squat":
        for s, g in (("l", 1), ("r", -1)):
            aim(rig, "thigh_" + s, (g * .25, -.35, 1)); aim(rig, "calf_" + s, (g * .05, -1, -.45)); aim(rig, "foot_" + s, (g * .1, -.4, 1))
        aim(rig, "thigh_r", (-.2, -1, -.35)); aim(rig, "calf_r", (-.1, -.6, -1))
        aim(rig, "upperarm_l", (.6, -.6, .7)); aim(rig, "lowerarm_l", (.1, .8, .7)); aim(rig, "upperarm_r", (-.8, -.7, -.4)); aim(rig, "lowerarm_r", (-.3, -.4, .9))
    bpy.context.view_layer.update()


def morph(k):
    for o in bpy.data.objects:
        if o.type == "MESH" and o.data.shape_keys:
            for b in o.data.shape_keys.key_blocks[1:]: b.value = 1.0 if b.name in k else 0.0


class Sheet:
    def __init__(s, out, cols, w, h): s.out, s.c, s.w, s.h, s.im = out, cols, w, h, []

    def shot(s, *a, **k):
        p = f"{s.out}.{len(s.im)}.png"; bl.shot(p, *a, **k)
        s.im.append(Image.open(p).convert("RGB")); os.remove(p)

    def save(s):
        r = (len(s.im) + s.c - 1) // s.c
        o = Image.new("RGB", (s.c * s.w, r * s.h))
        for i, m in enumerate(s.im): o.paste(m, (i % s.c * s.w, i // s.c * s.h))
        o.save(s.out)


def top(): return max((o.matrix_world @ Vector(c))[2] for o in bpy.data.objects if o.type == "MESH" for c in o.bound_box)


def run(out, mode, files):
    big = "big" in mode; mode = mode.replace("big", "")
    n = {"face": 3, "body": 4, "pose": 4, "morph": 4, "crowd": 6, "hands": 3, "hair": 4, "portrait": 3}[mode]
    sz = {"face": (640, 760), "body": (460, 900), "pose": (520, 760), "morph": (400, 470), "crowd": (330, 620), "hands": (640, 520), "hair": (480, 560), "portrait": (560, 660)}[mode]
    if big: sz = (sz[0] * 3 // 2, sz[1] * 3 // 2)
    S = Sheet(out, n, *sz)
    for f in files:
        rig = load(f)
        t = top()
        bl.stage(ENG, 48, sz)
        eye = (bone_pos(rig, "eye_l") + bone_pos(rig, "eye_r")) / 2 if "eye_l" in rig.pose.bones else bone_pos(rig, "head") + [0, .06, .1]
        e = eye * [1, 1, .3] + [0, -.01, 0]
        if mode == "face":
            for y in (0, 35, 90): S.shot(e, y, 2, 1.25, 85)
        elif mode == "portrait":    # from 2.5 m: at rest, a smile, a laugh
            for m in ("", "smile", "laugh"):
                morph([m])
                for y in (0, 40, 90): S.shot(e, y, 1, 2.5, 165)
        elif mode == "hair":
            for y, p in ((25, 5), (110, 5), (180, 5), (-40, 25)): S.shot(e - [0, .06, .06], y, p, 1.9, 75)
        elif mode == "body":
            for y in (0, 40, 180, 270): S.shot((0, t * .5, 0), y, 4, t * 2.35, 72)
        elif mode == "pose":
            for k, y in (("up", 25), ("grip", 35), ("twist", 20), ("squat", 40), ("up", 200), ("grip", 0), ("twist", 200), ("squat", 230)):
                pose(rig, k); S.shot((0, t * .52, 0), y, 6, t * 2.6, 60)
        elif mode == "morph":
            ks = next((o.data.shape_keys.key_blocks.keys()[1:] for o in bpy.data.objects if o.type == "MESH" and o.data.shape_keys), [])
            for k in [""] + list(ks): morph([k]); S.shot(e - [0, .02, 0], 18, 2, 1.25, 85)
            morph(["blink_l", "blink_r", "smile"]); S.shot(e - [0, .02, 0], 18, 2, 1.25, 85)
        elif mode == "crowd":
            for y in (20, 200): S.shot((0, t * .5, 0), y, 4, t * 2.6, 72)
        elif mode == "hands":
            h = bone_pos(rig, "middle_01_l"); S.shot(h, 60, 10, .75, 60); S.shot(h, 200, 30, .75, 60)
            f = bone_pos(rig, "foot_l"); S.shot(f * [0, 0, 0] + [0, .1, .05], 40, 18, 1.5, 65)
    S.save()


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    run(a[0], a[1], a[2:])
