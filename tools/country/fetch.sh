#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Downloads the CC0 photos used by the country buildings. Usage: fetch.sh <dir>
set -euo pipefail
D=${1:?target directory}; mkdir -p "$D"; cd "$D"
get() { [ -s "$2" ] || { curl -fsSL --retry 5 -A "fairwhirl-assets" -o "$2.part" "$1" && mv "$2.part" "$2"; }; }
for t in castle_wall_varriation church_bricks_03 weathered_brown_planks wood_planks_grey rusty_metal_02 roof_slates_02; do
  for m in diff nor_gl; do
    get "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/$t/${t}_${m}_1k.jpg" "${t}_$m.jpg"
  done
done
