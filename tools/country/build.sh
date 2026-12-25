#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes the country buildings, animals and small boats and adds them to a bundle that has the village in it already.
# Run inside the dev container. Usage: build.sh [source dir] [bundle dir] [work dir]
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/village}; OUT=${2:-/fw/assets-bundle}; TEX=${3:-/tmp/country-tex}
mkdir -p "$TEX"; ../village/fetch.sh "$SRC"; ./fetch.sh "$SRC"; python3 ../village/textures.py "$SRC" "$TEX"; python3 textures.py "$SRC" "$TEX"
rm -rf "$TEX"/{glb,village,props,out}; mkdir -p "$TEX"/{glb,village,props,out}
blender -b --python-exit-code 1 -P build.py -- "$TEX" "$TEX/glb" | grep -E "PIECE|Error|Trace"
for f in "$TEX"/glb/*.glb; do
  case $(basename "$f") in sheep_*|pony_*|canoe*) mv "$f" "$TEX/props/" ;; *) mv "$f" "$TEX/village/" ;; esac
done
for d in village props; do python3 add.py "$TEX/$d" "$TEX/out/$d" "$OUT/$d"; done
