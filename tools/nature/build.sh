#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Build sky, ground, plants, rocks and fonts. Needs the fairwhirl-dev image.
# usage: tools/nature/build.sh <scratch dir>   (sources in <scratch>/assets-src/nature, output in <scratch>/assets-bundle)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
run=$(cd "${1:?scratch dir}" && pwd)
mkdir -p "$run/assets-src/nature" "$run/assets-bundle/fonts" "$run/tmp/nature"
dev() {
  docker run --rm --init --memory 8g --cpus "${CPUS:-6}" --device /dev/dri/renderD128 --security-opt label=disable \
    -u "$(id -u):$(id -g)" -e HOME=/tmp/home -e PYTHONDONTWRITEBYTECODE=1 -v "$here:/src/tools/nature:ro" -v "$run:/fw" \
    -w /src/tools/nature "${IMG:-fairwhirl-dev}" "$@"
}
blend() { dev blender -b --python-exit-code 1 -P "$@"; }
dev python3 fetch.py
dev python3 sky.py
blend rough.py
dev python3 ground.py
blend cards.py
dev python3 plants.py
blend impostors.py
dev python3 rocks.py
blend boulders.py
for w in Regular SemiBold Bold Heavy Black BoldItalic HeavyItalic BlackItalic; do
  cp "$run/assets-src/nature/font/Aileron-$w.otf" "$run/assets-bundle/fonts/"
done
echo "bundle ready in $run/assets-bundle; run sources.py to refresh sources.toml"
