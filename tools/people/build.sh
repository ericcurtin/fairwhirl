#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes every person. Run inside the dev container.
# Usage: build.sh [source dir] [output dir] [work dir] [name...]   JOBS sets how many run at once.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/mh}; OUT=${2:-/fw/assets-bundle/people}; TEX=${3:-/tmp/people-tex}; shift $(($# < 3 ? $# : 3))
mkdir -p "$OUT" "$TEX"; ./fetch.sh "$SRC"
export MH_SRC=$SRC TMP_TEX=$TEX
[ $# -gt 0 ] || set -- saige saige_b saige_c saige_v2 saige_v2_b saige_v2_c saige_v3 saige_v3_b saige_v3_c crappy crappy_b crappy_v2 crappy_v2_b crappy_v2_c juno bruno moss $(seq -f "crowd_%02g" 12) $(seq -f "crowd_%02g" 21 28)
printf '%s\n' "$@" | xargs -P "${JOBS:-4}" -I{} bash -c 'set -o pipefail; blender -b --python-exit-code 1 -P build.py -- "$0" {} 2>&1 | grep -E "BUILT|Error|Trace"' "$OUT"
python3 check.py "$OUT"
