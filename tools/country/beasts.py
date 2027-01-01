# SPDX-License-Identifier: Apache-2.0
"""Animals: soft bodies grown together from simple shapes, one mesh each in a natural pose."""
from country import *
import bmesh

TILE.update(fleece=.42, coat=.5)
kit.CUSTOM["fleece"] = lambda: kit.material("fleece", "fleece_c.jpg", None, "fleece_n.jpg", rough=.95)
for a_, h_ in {"black": "3a3532", "bay": "9a6338", "dark": "3a2a22", "cream": "e6d6b8", "white": "f2ede2", "fawn": "b98d5e", "dun": "c3a173", "biscuit": "a8733f"}.items(): kit.CUSTOM["coat:" + a_] = lambda n="coat_" + a_, h=h_: kit.material(n, "coat_c.jpg", lin(h), "coat_n.jpg", rough=.75)
for a_, (h_, r_) in {"hoof": ("4a4038", .6), "eye": ("15110e", .12), "skin": ("d8a596", .7), "horn": ("a89878", .55), "tongue": ("c9686c", .5), "collar": ("2f6f78", .6)}.items(): kit.CUSTOM["flesh:" + a_] = lambda n=a_, h=h_, r=r_: kit.material(n, None, lin(h), rough=r)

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
        c = p.center; k = paint(c, p.normal); a = max(range(3), key=lambda i: abs(p.normal[i])); g.poly([n.vertices[i].co.copy() for i in p.vertices], k, [(n.vertices[i].co[(1, 0, 0)[a]], n.vertices[i].co[(2, 2, 1)[a]]) for i in p.vertices], [n.vertices[i].normal.copy() for i in p.vertices])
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

@piece(ao=.6, damp=0)
def pony_a(g):
    """Bay pony with a mealy nose, grazing."""
    def body(s):
        egg(s, (0, .10, .86), (.255, .52, .27)); egg(s, (0, -.32, .90), (.215, .27, .27)); egg(s, (0, .48, .93), (.24, .27, .26)); limb(s, [(0, -.36, 1.0, .19), (0, 0, .985, .17), (0, .42, 1.0, .19)]); limb(s, [(0, -.38, .98, .20), (.015, -.62, .91, .145), (.03, -.82, .76, .112), (.045, -.98, .60, .092)])
        limb(s, [(.045, -.98, .61, .090), (.055, -1.06, .47, .104), (.060, -1.13, .32, .076), (.065, -1.18, .19, .058), (.068, -1.20, .13, .056)]); egg(s, (.055, -1.0, .43), (.068, .085, .11))
        for x in (-.13, .13):
            f = .07 if x > 0 else -.07; limb(s, [(x, -.36, .80, .13), (x, -.36 + f * .4, .56, .076), (x, -.37 + f, .38, .056), (x, -.36 + f, .22, .038), (x, -.37 + f, .10, .042), (x, -.39 + f, .05, .058), (x, -.40 + f, 0, .064)])
            limb(s, [(x, .50, .84, .17), (x * 1.05, .52 - f * .3, .62, .115), (x, .62 - f, .42, .062), (x, .60 - f, .22, .042), (x, .59 - f, .10, .044), (x, .56 - f, .05, .060), (x, .55 - f, 0, .066)])
    def coat(c, n): return "flesh:hoof" if c.z < .055 else "coat:dark" if c.z < .34 and c.y > -.8 else "coat:fawn" if (c - V((.068, -1.20, .12))).length < .10 else "coat:bay"
    grown(g, body, coat, .024, 6, 2900)
    for s in (-1, 1):                                   # ears, eyes
        e = V((.047 + s * .058, -.965, .66)); g.poly([e + V((-.03, 0, 0)), e + V((.03, 0, 0)), e + V((s * .012, -.06, .13))], "coat:bay"); g.poly([e + V((.03, .012, 0)), e + V((-.03, .012, 0)), e + V((s * .012, -.05, .13))], "coat:dark"); g.blob((.055 + s * .086, -1.10, .47), .020, "flesh:eye", 1, 0, 1)
    r = g.rng
    g.path([(0, -.34, 1.16), (.005, -.52, 1.11), (.015, -.66, 1.03), (.03, -.84, .87), (.045, -1.0, .70), (.05, -1.07, .60)], .05, "coat:dark", 6, True, [.02, .05, .055, .055, .05, .03])
    for s in (-1, 1):                                   # mane falls to both sides with a ragged edge; tail
        rows = []
        for i in range(25):
            t = i / 24; a = V((.0, -.36, 1.17)).lerp(V((.015, -.66, 1.05)), t / .5) if t < .5 else V((.015, -.66, 1.05)).lerp(V((.045, -1.0, .70)), (t - .5) / .5); k = min(1, .35 + t * 2.5, .5 + (1 - t) * 4) * (1.0 if s > 0 else .72); d = (.02 + r.uniform(0, .13)) * k; back = V((0, .35, -.94)); w = .205 - .085 * t
            rows.append([a + V((s * w * q, 0, 0)) + back * (w * z + d * e) for q, z, e in ((0, -.14, 0), (.62, -.04, 0), (1.02, .30 * k, 0), (1.12, .58 * k, 1))])
        grid(g, rows, "coat:dark", flip=s > 0); grid(g, [[p - V((s * .012, 0, .004)) for p in q] for q in rows], "coat:dark", flip=s < 0)
        t = i / 29; a = V((.0, -.40, 1.16)).lerp(V((.015, -.66, 1.04)), t / .5) if t < .5 else V((.015, -.66, 1.04)).lerp(V((.045, -1.0, .69)), (t - .5) / .5); s = 1; s = 1 if i % 3 else -1; p = [a + V((q.x * s, q.y, q.z)) for q in (V((-.02, 0, .0)), V((.09, -.01, -.03)), V((.135, .03, -.11)), V((.14 + r.uniform(-.015, .015), .06 + r.uniform(-.04, .04), -.17 - r.uniform(0, .08))))]; g.path(p, .026, "coat:dark", 4, True, [.03, .034, .028, .004])
    for i in range(12): x = r.uniform(-.05, .05); y = r.uniform(-.02, .04); g.path([(x * .4, .72, 1.02), (x, .82 + y, .94), (x * 1.6, .86 + y, .66), (x * 1.5, .82 + y, .36), (x * 1.1, .80 + y, .20 + r.uniform(0, .08))], .03, "coat:dark", 4, True, [.03, .042, .044, .034, .006])

def melt(g, parts, mat, cell=.008, soft=.010, count=8000, bumps=None):
    """Shapes flow into each other: a field of round limbs and eggs, its surface in small quads. parts: [(x, y, z, radius), ...] or (centre, radii, turn)."""
    lo, hi = np.array((-.5, -.75, -.03)), np.array((.5, .6, 1.0)); n = ((hi - lo) / cell).astype(int) + 1; at = np.stack(np.meshgrid(*[lo[i] + cell * np.arange(n[i]) for i in range(3)], indexing="ij"), -1).astype(np.float32); total = np.zeros(n, np.float32)
    def near(d): total[...] += np.exp(np.clip(-d / soft, -60, 25))
    for p in parts:
        if isinstance(p, tuple):
            c, r, turn = p; q = (at - np.array(c, np.float32)) @ np.array(turn.to_3x3() if turn else Matrix.Identity(3), np.float32); r = np.array(r, np.float32); a = np.linalg.norm(q / r, axis=-1); near(a * (a - 1) / np.maximum(np.linalg.norm(q / r ** 2, axis=-1), 1e-6))
        else:
            best = None
            for a, b in zip(p, p[1:]):
                a, b = np.array(a, np.float32), np.array(b, np.float32); u = b[:3] - a[:3]; t = np.clip((at - a[:3]) @ u / (u @ u), 0, 1); d = np.linalg.norm(at - a[:3] - t[..., None] * u, axis=-1) - a[3] - t * (b[3] - a[3]); best = d if best is None else np.minimum(best, d)
            near(best)
    f = -soft * np.log(np.maximum(total, 1e-30)); inside = f < 0; co, hits = np.zeros((*(n - 1), 3), np.float32), np.zeros(n - 1, np.float32); quads = []
    for ax in range(3):
        b, c = (ax + 1) % 3, (ax + 2) % 3; f0, f1 = (np.moveaxis(f, ax, 0)[k] for k in (slice(None, -1), slice(1, None))); cut = np.argwhere(np.moveaxis((f0 < 0) != (f1 < 0), 0, ax)); i = tuple(cut.T); w0, w1 = f[i], f[tuple((cut + np.eye(3, dtype=int)[ax]).T)]; spot = at[i].copy(); spot[:, ax] += cell * w0 / (w0 - w1); ring = []
        for db, dc in ((0, 0), (-1, 0), (-1, -1), (0, -1)): k = cut.copy(); k[:, b] += db; k[:, c] += dc; np.add.at(co, tuple(k.T), spot); np.add.at(hits, tuple(k.T), 1); ring.append(k)
        q = np.stack(ring, 1); q[w0 > 0] = q[w0 > 0][:, ::-1]; quads.append(q)
    used = np.argwhere(hits > 0); name = np.zeros(n - 1, int); name[tuple(used.T)] = np.arange(len(used)); vs = co[tuple(used.T)] / hits[tuple(used.T)][:, None]; fs = name[tuple(np.moveaxis(np.concatenate(quads), -1, 0))]
    me = bpy.data.meshes.new("b"); me.from_pydata(vs.tolist(), [], fs.tolist()); me.update(); ob = bpy.data.objects.new("b", me); bpy.context.scene.collection.objects.link(ob)
    if bumps:
        for v, d in [(v, v.normal * bumps(v.co)) for v in me.vertices]: v.co += d
    m = ob.modifiers.new("d", "DECIMATE"); m.ratio = min(1, count / (2 * len(fs))); me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    for p in me.polygons: a = max(range(3), key=lambda i: abs(p.normal[i])); v = [me.vertices[i] for i in p.vertices]; g.poly([q.co.copy() for q in v], mat, [(q.co[(1, 0, 0)[a]], q.co[(2, 2, 1)[a]]) for q in v], [q.normal.copy() for q in v])
    bpy.data.objects.remove(ob)
def step(a, b, x): x = min(1, max(0, (x - a) / (b - a))); return x * x * (3 - 2 * x)

def dog_coat(p):
    """White bib, ruff, blaze, socks and tail tip on a ginger coat that is darker along the back."""
    w = .020 * noise.noise(p * 24) + .012 * noise.noise(p * 60); x, y, z = abs(p.x), p.y + w, p.z + w; f = lambda a, b, q: step(a, b, q)
    bib = f(-.150, -.185, y - .62 * x) * f(.20, .27, z) * f(.66, .62, z); ruff = f(.50, .53, z) * f(.615, .590, z) * f(-.02, -.10, y); sock = f(.150, .110, z) * f(-.10, -.13, y); toes = f(.060, .040, z) * f(.00, -.04, y); tip = f(.105, .065, (p - V((.310, .17, .04))).length)
    nose = f(-.300, -.325, y) * f(.60, .62, p.z); blaze = f(.022, .010, x - .05 * max(0, .74 - p.z)) * f(-.215, -.235, p.y) * f(.64, .66, p.z); chin = f(.662, .640, p.z) * f(-.19, -.22, p.y); white = max(bib, ruff, sock, toes, tip, nose, blaze, chin)
    a, b, c = (V(lin(h)[:3]) for h in ("b0713a", "6e4323", "f4efe6")); dark = f(.02, .14, p.y) * f(.16, .30, p.z) * .7 + f(.76, .82, p.z) * .6 + .25 * noise.noise(p * 9); k = a.lerp(b, min(1, max(0, dark))).lerp(c, white); inner = f(.755, .775, p.z) * f(.021, .012, abs(x - .066)) * f(-.212, -.222, p.y); return k.lerp(V(lin("d9a994")[:3]), .7 * inner)

@piece(ao=.5, damp=0, dye=("coat", dog_coat))
def sheepdog(g):
    """A working dog that sits and waits, one ear up."""
    b = [[(0, -.15, .46, .100), (0, -.06, .38, .116), (0, .07, .27, .130), (0, .14, .18, .130)], ((0, .16, .165), (.132, .115, .125), None), ((0, -.16, .43), (.100, .100, .15), None), ((0, -.165, .52), (.085, .088, .085), None),
         [(0, -.155, .52, .078), (0, -.185, .60, .066), (0, -.205, .68, .058)], ((0, -.222, .700), (.066, .078, .058), None), [(0, -.262, .686, .044), (0, -.320, .668, .033), (0, -.366, .662, .026)], ((0, -.374, .664), (.024, .018, .022), None), [(0, -.27, .655, .028), (0, -.352, .638, .016)],
         [(0, .17, .09, .042), (.03, .29, .055, .044), (.12, .345, .048, .050), (.22, .315, .048, .050), (.285, .235, .044, .040), (.310, .165, .040, .018)]]
    for x in (-1, 1):
        b += [((x * .070, -.160, .40), (.050, .062, .095), None), [(x * .076, -.17, .38, .046), (x * .080, -.178, .27, .036), (x * .080, -.195, .16, .028), (x * .080, -.192, .07, .027), (x * .081, -.205, .034, .027)], ((x * .082, -.222, .024), (.029, .046, .022), None),
              ((x * .105, .10, .160), (.060, .130, .125), R(-12, "X")), [(x * .130, .00, .13, .052), (x * .145, -.05, .070, .036), (x * .148, .05, .034, .028)], [(x * .148, .05, .030, .027), (x * .152, -.07, .026, .026)], ((x * .154, -.092, .022), (.029, .044, .020), None), ((x * .040, -.240, .668), (.026, .036, .026), None)]
    # One ear stands, the other folds over at the tip.
    b += [[(.046, -.200, .735, .026), (.060, -.200, .775, .019), (.068, -.204, .822, .007)], [(-.046, -.200, .735, .026), (-.064, -.204, .772, .019), (-.078, -.222, .788, .014), (-.088, -.244, .772, .008)]]
    def shag(p):
        ruff = math.exp(-((p.z - .46) / .09) ** 2 - ((p.y + .2) / .12) ** 2); face = 1 - .95 * step(.60, .66, p.z); legs = step(.02, .2, p.z)
        return ((.006 * noise.noise(V((p.x * 38, p.y * 38, p.z * 12))) + .006 * noise.noise(V((p.x * 80, p.y * 80, p.z * 26)))) * (.25 + legs) + .010 * ruff) * face + .001
    melt(g, b, "coat:white", bumps=shag)
    for s in (-1, 1): g.blob((s * .0330, -.2885, .7085), .0120, "flesh:eye", 2, 0, 1)
    g.blob((0, -.392, .672), .0150, "flesh:eye", 2, 0, .8)
