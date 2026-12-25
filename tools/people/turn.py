# SPDX-License-Identifier: Apache-2.0
"""Head studies of a finished GLB. blender -b -P turn.py -- out.png columns size file.glb "yaw,pitch,light,morph+morph" ...
light: sun, back (sun from behind, face in shade) or soft. A shot may start with "zoom:"."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, numpy as np
from mathutils import Vector
import bl, preview

SUN = dict(sun=((-.55, -.80, -.95), 3.0, .75), back=((.45, -.75, 1.0), 3.4, .75), soft=((-.3, -.8, -1.0), 1.0, 1.05), side=((-1.0, -.75, -.25), 3.0, .75))


def light(k):
    d, e, w = SUN[k]; o = bpy.data.objects["sun"]
    o.rotation_euler = Vector(bl.TO_BL @ np.array(d)).to_track_quat("-Z", "Y").to_euler(); o.data.energy = e; o.data.angle = .05
    b = bpy.context.scene.world.node_tree.nodes["Background"]; b.inputs[1].default_value = w; b.inputs[0].default_value = (.72, .80, .95, 1)


def run(out, cols, size, path, shots):
    size = int(size); S = preview.Sheet(out, int(cols), size, int(size * 1.15)); rig = preview.load(path)
    bl.stage("CYCLES", int(os.environ.get("SAMPLES", 40)), (S.w, S.h))
    bpy.data.objects["ground"].data.materials[0].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.22, .34, .10, 1)
    eye = (preview.bone_pos(rig, "eye_l") + preview.bone_pos(rig, "eye_r")) / 2; at = eye * [1, 1, .35] + [0, -.018, 0]
    for q in shots:
        near = 1.0
        if ":" in q: z, q = q.split(":"); near = float(z)
        y, p, l, m = (q.split(",") + [""])[:4]; light(l); preview.morph(m.split("+"))
        S.shot(at + ([0, .010, .03] if near > 1.5 else [0, 0, 0]), float(y), float(p), 1.35, 105 * near)
    S.save()


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    run(*a[:4], a[4:])
