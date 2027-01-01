#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Makes all sounds. Run inside the dev container. Usage: build.sh [source dir] [output dir]
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; SRC=${1:-/fw/assets-src/sound}; OUT=${2:-/fw/assets-bundle/sound}
./fetch.sh "$SRC"
( cd "$SRC"
  for z in *.7z; do [ -d "${z%.7z}" ] || { mkdir "${z%.7z}"; (cd "${z%.7z}" && cmake -E tar xf "../$z"); }; done
  for z in *.zip; do [ -d "${z%.zip}" ] || python3 -m zipfile -e "$z" "${z%.zip}"; done )
python3 build.py "$SRC" "$OUT"
python3 golfers_b.py "$OUT"
python3 wow.py "$OUT"
python3 check.py "$OUT" "${SHEET:-/tmp/sound-sheet.png}"
