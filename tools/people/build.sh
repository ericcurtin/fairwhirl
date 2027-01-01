#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes every person. Run inside the dev container.
# Usage: build.sh [source dir] [output dir] [work dir] [name...]   JOBS sets how many run at once.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/mh}; OUT=${2:-/fw/assets-bundle/people}; TEX=${3:-/tmp/people-tex}; shift $(($# < 3 ? $# : 3))
mkdir -p "$OUT" "$TEX"; ./fetch.sh "$SRC"
export MH_SRC=$SRC TMP_TEX=$TEX
[ $# -gt 0 ] || set -- saige saige_b saige_c saige_v2 saige_v2_b saige_v2_c saige_v5 saige_v5_b saige_v5_c saige_v6 saige_v6_b saige_v6_c saige_v7 saige_v7_b saige_v7_c crappy crappy_b crappy_v4 crappy_v4_b crappy_v3_c juno_v2 odalys_v2 odalys_v2_b pim_v3 pim_v3_b marisol_v2 marisol_v2_b ignatius_v2 ignatius_v2_b xiulan_v2 xiulan_v2_b liger_v2 liger_v2_b cory_v2 cory_v2_b baz_v2 baz_v2_b desmond_v2 desmond_v2_b inga_v2 anjali_v2 anjali_v2_b teuvo_v2 teuvo_v2_b dot_v2 bruno_v3 moss_v3 $(printf "fan_%02d " 1 2 4 5 7 8 10 11 12 21 23 24 25 26 27 28)
printf '%s\n' "$@" | xargs -P "${JOBS:-4}" -I{} bash -c 'set -o pipefail; blender -b --python-exit-code 1 -P build.py -- "$0" {} 2>&1 | grep -E "BUILT|Error|Trace"' "$OUT"
python3 slim.py "$OUT"/{odalys_v2,odalys_v2_b,pim_v3,pim_v3_b,marisol_v2,marisol_v2_b,ignatius_v2,ignatius_v2_b,xiulan_v2,xiulan_v2_b,liger_v2,liger_v2_b,cory_v2,cory_v2_b,baz_v2,baz_v2_b,desmond_v2,desmond_v2_b,inga_v2,anjali_v2,anjali_v2_b,teuvo_v2,teuvo_v2_b,dot_v2}.glb
python3 check.py "$OUT"
