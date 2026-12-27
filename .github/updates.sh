#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# updates.sh PACKAGE TAG: installs the package of release TAG as a player does and lets it update itself.
set -euo pipefail
export MSYS_NO_PATHCONV=1
newest=$(gh release view --repo "$GITHUB_REPOSITORY" --json tagName --jq .tagName)
get() { gh release download "$1" --repo "$GITHUB_REPOSITORY" --pattern "$2"; }

case $1 in
  linux-*)
    app=./fairwhirl-$1.AppImage
    export APPIMAGE_EXTRACT_AND_RUN=1
    get "$2" "${app#./}"
    chmod +x "$app"
    ;;
  windows-*)
    app=$(cygpath "$LOCALAPPDATA")/Programs/Fairwhirl/fairwhirl.exe
    get "$2" "fairwhirl-$1-setup.exe"
    "./fairwhirl-$1-setup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
    ;;
esac
version() { "$app" --version | tr -d '\r'; }
[ "v$(version)" = "$2" ]
"$app" --update | tee said.txt
[ "v$(version)" = "$newest" ]
if [[ $1 == windows-* ]]; then
  # The uninstaller of the old version takes everything away.
  dir=$(dirname "$app")
  ls "$dir/v${newest#v}/assets" >/dev/null
  "$dir/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
  for _ in $(seq 60); do [ -e "$dir" ] || break; sleep 1; done
  [ ! -e "$dir" ]
fi
