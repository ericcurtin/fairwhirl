# SPDX-License-Identifier: Apache-2.0
"""Builds the country buildings. Usage: blender -b -P build.py -- <tex dir> <out dir> [names...]"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import country
from country import *
for m in ("links", "parkland", "heath", "autumn", "beasts"):
    if os.path.exists(os.path.join(HERE, m + ".py")): __import__(m)

def make(name, out, far, tex):
    clear(); setup(tex, os.path.join(HERE, "..", "village", "colours.json"), "_s"); CELLS.clear(); CELLS.update(json.load(open(tex + "country.json"))); Geo.fine = far
    g = Geo(sum(map(ord, name)), far=far); extra = P[name](g) or []; k = dict(ARGS[name]); damp = k.pop("damp", 1.0); dye = k.pop("dye", None); polys = atlas(seen(g.p) if far else g.p); f = name + "_lod1" if far else name; ob = mesh("lod1" if far else name, polys, **k)
    if damp: weather(ob, damp)
    if dye: tint(ob, *dye)
    Geo.fine = False; obs = [ob] + list(extra); bpy.context.view_layer.update(); export(out + f + ".glb", obs); d = ob.dimensions; n = sum(tris(o) for o in obs if o.type == "MESH")
    print("PIECE", f, json.dumps({"tris": n, "kb": os.path.getsize(out + f + ".glb") // 1024, "dims": [round(d[0], 1), round(d[2], 1), round(d[1], 1)], "nodes": [o.name for o in obs], "materials": [m.name for m in ob.data.materials]}), flush=True)

if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]; tex, out, only = a[0].rstrip("/") + "/", a[1].rstrip("/") + "/", a[2:]
    for n in only or P:
        if n not in P: continue
        make(n, out, False, tex)
        if n in LOD: make(n, out, True, tex)
