# SPDX-License-Identifier: Apache-2.0
"""Write sources.toml: one table per bundle file with author, licence and source."""
import glob, json, os
from common import OUT, SRC
from boulders_set import SET

HERE = os.path.dirname(os.path.abspath(__file__))
SKY = {"day": "kloofendal_48d_partly_cloudy_puresky", "gold": "kloppenheim_06_puresky", "bright": "rustig_koppie_puresky"}
LIME = ["ph:marble_cliff_04", "ph:marble_cliff_05"]
GROUND = {"fairway": ["acg:Grass005"], "green": ["acg:Grass008"], "rough": [], "sand": ["acg:Ground093C"], "sand_smooth": ["acg:Ground093C"],
          "beach": ["acg:Ground055S"], "beach_wet": ["acg:Ground061"], "seabed": ["acg:Ground096A"], "rock": LIME, "rock_pale": ["ph:rock_boulder_dry"],
          "path": ["ph:stadium_limestone_gravel_floor"], "dirt": ["ph:dirt_floor"], "pebbles": ["ph:ganges_river_pebbles"], "scrub": ["ph:withered_grass", "acg:Grass004"]}
BARK = {"pine": "pine_bark", "oak": "jolcham_oak_bark_01", "olive": "bark_willow", "smooth": "japanese_camphor_bark", "cherry": "sakura_bark", "palm": "palm_bark", "fanpalm": "palm_tree_bark"}
OWN = "Fairwhirl contributors"


def credit(refs):
    """Authors and page links; empty for self-made files."""
    who, url = [], []
    for r in refs:
        k, i = r.split(":")
        if k == "ph":
            url.append(f"https://polyhaven.com/a/{i}")
            who += [a for a in json.load(open(f"{SRC}/api/info_{i}.json"))["authors"]]
        else:
            url.append(f"https://ambientcg.com/a/{i}")
            who.append("Lennart Demes (ambientCG)")
    return ", ".join(dict.fromkeys(who)) or OWN, url


def entry(p):
    d, f = p.split("/", 1)
    n = os.path.splitext(os.path.basename(f))[0]
    if d == "sky":
        return ("sky.py", [f"ph:{SKY[n.split('_')[0].split('.')[0]]}"] if n != "sky" else [f"ph:{v}" for v in SKY.values()])
    if d == "ground":
        b = n.rsplit("_", 1)[0]
        return ("ground.py", GROUND.get(b, []))
    if d == "plants":
        if "_bark_" in n:
            return ("plants.py", [f"ph:{BARK[n.split('_bark_')[0]]}"])
        return ("cards.py" if f.endswith("_leaves.png") else "impostors.py" if n.startswith("impostors") else "plants.py", [])
    if d == "rocks":
        return ("boulders.py", [f"ph:{SET[n][0]}"]) if n in SET else ("rocks.py", LIME)


def main():
    o = ["# SPDX-License-Identifier: Apache-2.0", "# Written by tools/nature/sources.py. Everything here is CC0-1.0: public domain sources or made by our own scripts."]
    q = lambda s: json.dumps(s, ensure_ascii=False)
    for p in sorted(glob.glob(f"{OUT}/fonts/*") + [x for d in ("sky", "ground", "plants", "rocks") for x in glob.glob(f"{OUT}/{d}/**/*", recursive=True)]):
        if os.path.isdir(p):
            continue
        r = os.path.relpath(p, OUT)
        if r.startswith("fonts/"):
            who, url, by = "Sora Sagano", ["https://dotcolon.net/fonts/aileron", "https://dotcolon.net/files/fonts/aileron_0102.zip"], None
        else:
            by, refs = entry(r)
            who, url = credit(refs)
        o += ["", "[[file]]", f"path = {q(r)}", f"author = {q(who)}", 'licence = "CC0-1.0"', f"source = {json.dumps(url)}"]
        if by:
            o.append(f'made_by = "tools/nature/{by}"')
    open(f"{HERE}/sources.toml", "w").write("\n".join(o) + "\n")
    print("sources.toml", sum(x == "[[file]]" for x in o), "files")


if __name__ == "__main__":
    main()
