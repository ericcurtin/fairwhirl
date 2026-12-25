#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes the golf props. Run inside the dev container. Usage: build.sh [source dir] [output dir] [work dir]
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/village}; OUT=${2:-/fw/assets-bundle/props}; TEX=${3:-/tmp/props-tex}
mkdir -p "$TEX"; ../village/fetch.sh "$SRC"; python3 textures.py "$SRC" "$TEX"
rm -rf "$TEX/glb"; mkdir -p "$TEX/glb"; blender -b --python-exit-code 1 -P props.py -- "$TEX" "$TEX/glb" | grep -E "PIECE|Error|Trace"
python3 ../village/share.py "$TEX/glb" "$OUT.new" bag_c=512 ball_c=512 ball_n=512 balloon=512 face_c=512 face_n=512
python3 ../village/share.py --swap "$OUT.new" "$OUT"; rm -rf "$OUT.new"
