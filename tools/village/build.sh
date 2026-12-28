#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes the village models and their shared pictures. Run inside the dev container. Usage: build.sh [source dir] [output dir] [work dir]
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/village}; OUT=${2:-/fw/assets-bundle/village}; TEX=${3:-/tmp/village-tex}
mkdir -p "$TEX"; ./fetch.sh "$SRC"; python3 textures.py "$SRC" "$TEX"
rm -rf "$TEX/glb"; mkdir -p "$TEX/glb"; blender -b --python-exit-code 1 -P village.py -- "$TEX" "$TEX/glb" | grep -E "PIECE|Error|Trace"
[ -s "$TEX/shakes_c.jpg" ] || python3 ../country/textures.py "$SRC" "$TEX"
blender -b --python-exit-code 1 -P villas.py -- "$TEX" "$TEX/glb" | grep -E "PIECE|Error|Trace"
python3 share.py "$TEX/glb" "$OUT.new" far_c=1024 far_n=512 far_r=512 paint_c=512 paint_n=512 paint_r=512 leaf_c=512
python3 share.py --swap "$OUT.new" "$OUT"; rm -rf "$OUT.new"
# Light far versions of the finished buildings, those of tools/country too
blender -b --python-exit-code 1 -P far.py -- "$OUT" "$OUT" | grep -E "PIECE|Error|Trace"
blender -b --python-exit-code 1 -P far.py -- "$OUT" "$OUT" _lod2 | grep -E "PIECE|Error|Trace"
