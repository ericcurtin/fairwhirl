# SPDX-License-Identifier: Apache-2.0
"""Blender: far pictures of the plants of west_plants.py, plants/impostors_west.png and its normals, and the table
for the game, crates/game/src/world/cards_west.rs.
blender -b -P west_impostors.py"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import impostors
from common import OUT

# Only add at the end: the place in the list is the place in the picture. 32 fit.
NAMES = ["windcypress_a", "windcypress_b", "windcypress_c", "coastpine_a", "coastpine_b", "coastscrub_a", "coastscrub_b", "iceplant_a", "iceplant_b"]

if __name__ == "__main__":
    impostors.main(NAMES, "plants_west", "impostors_west")
    info = json.load(open(f"{OUT}/plants/plants_west.json"))["plants"]
    o = ["// SPDX-License-Identifier: Apache-2.0", "/// Plants in `plants/impostors_west.png`, two pictures each. Width and height in metres.",
         f"pub const CARDS: [(&str, f32, f32); {len(NAMES)}] = ["]
    for n in NAMES:
        i = info[n]["impostor"][0]
        o.append(f'    ("{n}", {i["width"]:.2f}, {i["height"]:.2f}),')
    open(f"{HERE}/../../crates/game/src/world/cards_west.rs", "w").write("\n".join(o + ["];"]) + "\n")
