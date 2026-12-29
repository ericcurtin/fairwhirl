# SPDX-License-Identifier: Apache-2.0
"""Write west/sources.toml: the files made by west_cards.py, west_plants.py and west_impostors.py."""
import json, os
from common import OUT
from sources import HERE, OWN, credit

# Bark scans from Poly Haven, by the name of the picture.
BARK = {"silver": "bark_willow", "darkpine": "pine_bark", "greyplate": "pine_bark", "peel": "japanese_camphor_bark", "boot": "palm_tree_bark", "blackbark": "jolcham_oak_bark_01"}


def main():
    J = json.load(open(f"{OUT}/plants/plants_west.json"))["plants"]
    files = {f"plants/{n}.glb": ("west_plants.py", []) for n in J}
    files |= {f"plants/tex/{i['species']}_leaves.png": ("west_cards.py", []) for i in J.values()}
    files |= {f"plants/tex/{b}_bark_{k}.jpg": ("west_plants.py", [f"ph:{s}"]) for b, s in BARK.items() for k in "cn"}
    files |= {f"plants/impostors_{s}{k}.png": ("west_impostors.py", []) for s in ("west", "dry") for k in ("", "_n")}
    o = ["# SPDX-License-Identifier: Apache-2.0", "# Written by tools/nature/west_sources.py. Everything here is CC0-1.0."]
    for p, (by, refs) in sorted(files.items()):
        assert os.path.exists(f"{OUT}/{p}"), p
        who, url = credit(refs) if refs else (OWN, [])
        o += ["", "[[file]]", f"path = {json.dumps(p)}", f"author = {json.dumps(who, ensure_ascii=False)}", 'licence = "CC0-1.0"',
              f"source = {json.dumps(url)}", f'made_by = "tools/nature/{by}"']
    os.makedirs(f"{HERE}/west", exist_ok=True)
    open(f"{HERE}/west/sources.toml", "w").write("\n".join(o) + "\n")
    print("west/sources.toml", len(files), "files")


if __name__ == "__main__":
    main()
