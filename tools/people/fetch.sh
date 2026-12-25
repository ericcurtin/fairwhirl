#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Downloads the CC0 human base, skins, teeth and face units. Usage: fetch.sh <dir>
set -euo pipefail
D=${1:?target directory}; mkdir -p "$D/x"; cd "$D"
B=https://files.makehumancommunity.org
get() {
  [ -s "$2" ] || { curl -fsSL --retry 5 -A "fairwhirl-assets" -o "$2.part" "$1" && mv "$2.part" "$2"; }
  echo "$3  $2" | sha256sum -c --quiet
}
get $B/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip makehuman_system_assets.zip b542127a8e25547c7c29c19f2d1d2adb9a664c80396ecd694095dbc8028a0107
get $B/asset_packs/skins01/skins01_cc0.zip skins01.zip 7495ab99287053bd19ff1636114e64b608994d9f7437fea6cc75ea387f96dba9
get $B/functional/faceunits01.zip faceunits01.zip d113107bd7eb59f3af4df6fc0ec29bfcc593f496d0b336aec14f086a80ce7146
get https://github.com/makehumancommunity/mpfb2/archive/refs/tags/v2.0.18.zip mpfb2-v2.0.18.zip ada7c4ff11e79cf6ed9b441bccabc52c9359f2848b988f66e89c14c30b21fed7
[ -d x/teeth/teeth_base ] || unzip -qo makehuman_system_assets.zip -d x
[ -d x/skins/toigo_light_skin_female_bronze ] || unzip -qo skins01.zip -d x
[ -d x/targets/faceunits ] || unzip -qo faceunits01.zip -d x
[ -d mpfb2-2.0.18/src/mpfb/data ] || unzip -qo mpfb2-v2.0.18.zip "mpfb2-2.0.18/src/mpfb/data/*" "mpfb2-2.0.18/LICENSE*" -d .
