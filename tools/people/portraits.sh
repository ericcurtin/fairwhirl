#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Photographs everybody for people/face with the real game. Run inside the dev container with a GPU.
# Usage: portraits.sh program master-dir output-dir [model...]   without names: all golfers, outfits, friends and the caddie
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")"; GAME=$1; MASTERS=$2; OUT=$3; shift 3
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
"$GAME" --headless --out "$TMP" --script "screen home; wait 3; portraits $*" --size 640x400 --quality high
python3 portraits.py "$TMP" "$MASTERS" "$OUT"
