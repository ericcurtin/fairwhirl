#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Downloads the CC0 textures used by the village and the props. Usage: fetch.sh <dir>
set -euo pipefail
D=${1:?target directory}; mkdir -p "$D"; cd "$D"
get() { [ -s "$2" ] || { curl -fsSL --retry 5 -A "fairwhirl-assets" -o "$2.part" "$1" && mv "$2.part" "$2"; }; }
for t in stone_wall yellow_stone_wall sandstone_blocks_05 cobblestone_floor_08 wood_shutter terracotta_floor_tiles clay_roof_tiles_02; do
  for m in diff nor_gl; do
    get "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/$t/${t}_${m}_1k.jpg" "${t}_$m.jpg"
  done
done
for t in RoofingTiles014A Plaster001 PaintedPlaster017 Fabric030; do
  get "https://ambientcg.com/get?file=${t}_1K-JPG.zip" "$t.zip"
  [ -s "${t}_1K-JPG_Color.jpg" ] || python3 -m zipfile -e "$t.zip" .
done
