# SPDX-License-Identifier: Apache-2.0
"""Puts finished models and their pictures into the bundle next to those of the other tools, and lists them.
Usage: add.py <finished GLBs> <staging> <bundle folder>. Files that belong to other tools are never touched."""
import filecmp, os, shutil, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, "..", "village"))
import share

PH = "https://polyhaven.com/a/"
PHOTO = {"fieldstone": [("Rob Tuytel (Poly Haven)", PH + "castle_wall_varriation")], "redbrick": [("Rob Tuytel (Poly Haven)", PH + "church_bricks_03")], "planking": [("Dimitrios Savva, Rico Cilliers (Poly Haven)", PH + "weathered_brown_planks")], "rustplate": [("Rob Tuytel (Poly Haven)", PH + "rusty_metal_02")]}
OWN = ("country", "fieldstone", "redbrick", "planking", "greyslate", "shakes", "clapboard", "upright", "rustplate", "fleece", "coat")

def lighter(path):
    """Vertex colours in one byte each instead of two."""
    j, data = share.read(path); done = {p["attributes"]["COLOR_0"] for m in j["meshes"] for p in m["primitives"] if "COLOR_0" in p["attributes"]}; out = b""; views = []; seen = {}
    for a in (k for k in range(len(j["accessors"]))):
        A = j["accessors"][a]; b = share.values(j, data, a)
        if a in done and A["componentType"] == 5123: b = bytes(b[1::2]); A.update(componentType=5121, normalized=True); A.pop("min", 0); A.pop("max", 0)
        v = {"buffer": 0, "byteOffset": len(out), "byteLength": len(b)}; t = j["bufferViews"][A["bufferView"]].get("target")
        if t: v["target"] = t
        A["bufferView"] = len(views); A.pop("byteOffset", 0); views.append(v); out += b + b"\0" * (-len(b) % 4)
    j["bufferViews"] = views; share.write(path, j, out)

def main(src, stage, live):
    share.main(src, stage); [lighter(f"{stage}/{f}") for f in os.listdir(stage) if f.endswith(".glb")]; os.makedirs(live + "/tex", exist_ok=True)
    listed = set(); toml = os.path.join(HERE, "sources.toml"); folder = os.path.basename(live.rstrip("/"))
    if os.path.exists(toml): listed = {l.split('"')[1] for l in open(toml) if l.startswith("path")}
    new = set()
    for f in sorted(os.listdir(stage)) + ["tex/" + t for t in sorted(os.listdir(stage + "/tex"))]:
        if f == "tex": continue
        p, to = f"{folder}/{f}", f"{live}/{f}"; mine = f.endswith(".glb") or f[4:].rsplit("_", 1)[0] in OWN
        if not mine:
            assert os.path.exists(to), f"{p} should be there already"
            continue
        if os.path.exists(to) and p not in listed and not filecmp.cmp(f"{stage}/{f}", to, False): raise SystemExit(f"{p} belongs to somebody else")
        shutil.copyfile(f"{stage}/{f}", to + ".new"); os.replace(to + ".new", to); new.add(p)
    with open(toml, "w") as o:
        o.write("# SPDX-License-Identifier: Apache-2.0\n# Models and most surfaces are made by our scripts; the listed CC0 photos are the ground of some shared pictures.\n")
        for p in sorted(listed | new):
            s = PHOTO.get(p.split("/")[-1].rsplit("_", 1)[0], []) if "/tex/" in p else []; a = "; ".join(["Fairwhirl project (model or synthesis)"] + [x[0] for x in s])
            o.write(f'\n[[file]]\npath = "{p}"\nauthor = "{a}"\nlicence = "CC0-1.0"\nsource = [{", ".join(chr(34) + x[1] + chr(34) for x in s)}]\nmade_by = "tools/country/build.sh"\n')
    print(f"{len(new)} files, {sum(os.path.getsize(live + p[len(folder):]) for p in new) / 1e6:.1f} MB")
main(*sys.argv[1:4])
