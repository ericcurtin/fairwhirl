# SPDX-License-Identifier: Apache-2.0
"""Animals: soft bodies grown together from simple shapes, one mesh each in a natural pose."""
from country import *
import bmesh

TILE.update(fleece=.42, coat=.5)
kit.CUSTOM["fleece"] = lambda: kit.material("fleece", "fleece_c.jpg", None, "fleece_n.jpg", rough=.95)
for a_, h_ in {"black": "3a3532", "bay": "9a6338", "dark": "3a2a22", "cream": "e6d6b8", "white": "f2ede2", "fawn": "b98d5e", "dun": "c3a173"}.items(): kit.CUSTOM["coat:" + a_] = lambda n="coat_" + a_, h=h_: kit.material(n, "coat_c.jpg", lin(h), "coat_n.jpg", rough=.75)
for a_, (h_, r_) in {"hoof": ("4a4038", .6), "eye": ("15110e", .12), "skin": ("d8a596", .7), "horn": ("a89878", .55)}.items(): kit.CUSTOM["flesh:" + a_] = lambda n=a_, h=h_, r=r_: kit.material(n, None, lin(h), rough=r)

def grown(g, build, paint, voxel=.03, soften=6, count=2600, bumps=None):
    """Joins shapes into one skin and gives it to g. paint(centre, normal) names the material."""
    s = Geo(3); build(s); me = bpy.data.meshes.new("b"); vs, fs = [], []
    for p in s.p: fs.append(range(len(vs), len(vs) + len(p[0]))); vs += p[0]
    me.from_pydata(vs, [], [list(f) for f in fs]); b = bmesh.new(); b.from_mesh(me); bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-4); b.to_mesh(me); b.free(); ob = bpy.data.objects.new("b", me); bpy.context.scene.collection.objects.link(ob); m = ob.modifiers.new("r", "REMESH"); m.mode = "VOXEL"; m.voxel_size = voxel; m = ob.modifiers.new("s", "SMOOTH"); m.iterations = soften; m.factor = .5
    def baked():
        d = bpy.context.evaluated_depsgraph_get(); e = ob.evaluated_get(d); n = bpy.data.meshes.new_from_object(e); ob.modifiers.clear(); ob.data = n; return n
    n = baked()
    if bumps:
        for v in n.vertices: v.co += v.normal * bumps(v.co)
    m = ob.modifiers.new("d", "DECIMATE"); m.ratio = min(1, count / max(sum(len(p.vertices) - 2 for p in n.polygons), 1)); n = baked()
    for p in n.polygons:
        c = p.center; k = paint(c, p.normal); g.poly([n.vertices[i].co.copy() for i in p.vertices], k, None, [n.vertices[i].normal.copy() for i in p.vertices])
    bpy.data.objects.remove(ob)
def egg(g, c, r, rot=0, seg=16, ax="X"):
    """Ellipsoid."""
    with g.push(T(*c) @ R(rot, ax) @ S(*r)): g.lathe([(math.cos(a), math.sin(a)) for a in (-pi / 2 + pi * i / 10 for i in range(11))], seg, "x")
def limb(g, pts): g.path([p[:3] for p in pts], .1, "x", 10, True, [p[3] for p in pts])

def sheep(g, grazing, face_c="coat:black", lying=False):
    lift = -.28 if lying else 0; hx = .10
    head = [(0, -.50, .72, .13), (hx * .5, -.66, .52, .10), (hx, -.78, .30, .085)] if grazing else [(0, -.48, .74 + lift, .14), (.03, -.62, .90 + lift, .105), (.06, -.70, 1.0 + lift, .10)]
    muzzle = [(hx, -.77, .30, .085), (hx + .01, -.85, .17, .068), (hx + .015, -.89, .08, .050)] if grazing else [(.06, -.69, 1.01 + lift, .095), (.078, -.79, .965 + lift, .066), (.09, -.875, .925 + lift, .050)]
    def wool(s): egg(s, (0, .02, .62 + lift), (.27, .50, .25)); egg(s, (0, -.30, .63 + lift), (.24, .26, .24)); egg(s, (0, .32, .62 + lift), (.265, .27, .26)); limb(s, head[:2] + [V(head[1]).lerp(V(head[2]), .85)]); limb(s, [(0, .56, .66 + lift, .055), (0, .62, .56 + lift, .05), (0, .63, .44 + lift, .035)]); [egg(s, (x, y, .47 + lift), (.10, .12, .13)) for x in (-.15, .15) for y in (-.32, .34)]
    grown(g, wool, lambda c, n: "fleece", .032, 5, 2100, lambda p: .022 * noise.noise(p * 11) + .012 * noise.noise(p * 23))
    def skin(s):
        limb(s, muzzle); egg(s, muzzle[0][:3], (.088, .10, .095))
        for x in (-.13, .13):
            for y, b in ((-.34, 1), (.36, -1)):
                if lying: limb(s, [(x * 1.2, y, .24, .06), (x * 1.55, y - .17, .075, .046), (x * 1.4, y - .05, .040, .034), (x * 1.3, y + .08, .036, .036)] if b > 0 else [(x * 1.6, y - .12, .20, .085), (x * 2.0, y + .06, .07, .045), (x * 2.05, y - .12, .040, .032), (x * 2.0, y - .26, .036, .036)]); continue
                f = .05 if (x > 0) == (y > 0) else -.03; limb(s, [(x, y, .46, .06), (x, y + f * .3 + (.03 if b < 0 else 0), .28, .036), (x, y + f + (.05 if b < 0 else 0), .24, .034), (x, y + f, .08, .028), (x, y + f - .015, .035, .036), (x, y + f - .02, .0, .038)])
    grown(g, skin, lambda c, n: "flesh:hoof" if c.z < .045 and not lying else "flesh:skin" if (c - V(muzzle[2][:3])).length < muzzle[2][3] * .95 and lying else face_c, .016, 3, 1200)
    m = V(muzzle[0][:3]); d = (V(muzzle[1][:3]) - m).normalized(); up = V((1, 0, 0)).cross(d).normalized(); up = -up if up.z < 0 and not grazing else up; up = up if up.y < 0 or not grazing else -up
    if grazing: up = V((0, -abs(d.z), abs(d.y))).normalized()
    for s in (-1, 1):
        e = m + V((s * .075, 0, 0)) - d * .01 + up * .035; tip = e + V((s * .125, 0, 0)) - d * .015 - V((0, 0, .02)); w = d * .034; g.poly([e - w, e + w, tip.lerp(e, .35) + w * 1.25, tip, tip.lerp(e, .35) - w * 1.25][::s], face_c); g.poly([q - up * .012 for q in (e - w, e + w, tip.lerp(e, .35) + w * 1.25, tip, tip.lerp(e, .35) - w * 1.25)][::-s], "flesh:skin")
        o = m + d * .055 + V((s * .062, 0, 0)) + up * .036; g.blob(o, .018, "flesh:eye", 1, 0, 1)
@piece(ao=.5, damp=0)
def sheep_a(g): sheep(g, True)
@piece(ao=.5, damp=0)
def sheep_b(g): sheep(g, False, "coat:white", True)
