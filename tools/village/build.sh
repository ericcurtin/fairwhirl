#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes the village models. Run inside the dev container. Usage: build.sh [source dir] [output dir] [work dir]
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/village}; OUT=${2:-/fw/assets-bundle/village}; TEX=${3:-/tmp/village-tex}
mkdir -p "$OUT" "$TEX"; ./fetch.sh "$SRC"; python3 textures.py "$SRC" "$TEX"
blender -b --python-exit-code 1 -P village.py -- "$TEX" "$OUT" | grep -E "PIECE|Error|Trace"
