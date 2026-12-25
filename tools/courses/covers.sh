#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Photographs the courses of views.txt for their cards: cover/<course-id>.jpg. Run inside the dev container with a GPU.
# Usage: covers.sh program output-dir [course-id...]   without ids: all of them
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; GAME=$1; OUT=$2; shift 2
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT; mkdir -p "$OUT"
S=""
while read -r id hole view; do
  [[ -z $id || $id == \#* ]] && continue
  [[ $# == 0 || " $* " == *" $id "* ]] || continue
  S+="play course=$id hole=$hole seed=3; until aim; hide hud; hold near $view; wait 1; still $id; hold off; "
done < views.txt
"$GAME" --headless --out "$TMP" --script "$S quit" --size 1600x912 --quality high --fps 15
python3 - "$TMP" "$OUT" <<'P'
import glob, os, sys
from PIL import Image

for f in sorted(glob.glob(f"{sys.argv[1]}/*.png")):
    im = Image.open(f).convert("RGB").resize((800, 456), Image.LANCZOS)
    im.save(f"{sys.argv[2]}/{os.path.basename(f)[:-4]}.jpg", quality=88, optimize=True)
P
