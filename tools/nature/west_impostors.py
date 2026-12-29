# SPDX-License-Identifier: Apache-2.0
"""Blender: far pictures of the plants of west_plants.py, plants/impostors_west.png and _dry.png with their normals, and the
tables for the game, crates/game/src/world/cards_west.rs and cards_dry.rs.
blender -b -P west_impostors.py [-- west|dry]"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import impostors
from common import OUT

# Only add at the end: the place in a list is the place in its picture. 32 fit.
SHEETS = {
    "west": ["windcypress_a", "windcypress_b", "windcypress_c", "coastpine_a", "coastpine_b", "coastscrub_a", "coastscrub_b", "iceplant_a", "iceplant_b"],
    "dry": ["cabbagepalm_a", "cabbagepalm_b", "greypine_a", "greypine_b", "eucalyptus_a", "eucalyptus_b", "creosote_a", "creosote_b", "mesquite_a", "mesquite_b"],
}

if __name__ == "__main__":
    only = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else SHEETS
    for sheet, names in ((k, SHEETS[k]) for k in only):
        impostors.main(names, "plants_west", f"impostors_{sheet}")
        info = json.load(open(f"{OUT}/plants/plants_west.json"))["plants"]
        o = ["// SPDX-License-Identifier: Apache-2.0", f"/// Plants in `plants/impostors_{sheet}.png`, two pictures each. Width and height in metres.",
             f"pub const CARDS: [(&str, f32, f32); {len(names)}] = ["]
        for n in names:
            i = info[n]["impostor"][0]
            o.append(f'    ("{n}", {i["width"]:.2f}, {i["height"]:.2f}),')
        open(f"{os.environ.get('RS') or HERE + '/../../crates/game/src/world'}/cards_{sheet}.rs", "w").write("\n".join(o + ["];"]) + "\n")
