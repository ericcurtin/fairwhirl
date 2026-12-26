#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# starts.sh PACKAGE: installs a package as a player does, starts the game once without a window, and removes it again.
set -euo pipefail
export MSYS_NO_PATHCONV=1
starts() { "$@" --help >help.txt && grep -q -- --demo help.txt; }

case $1 in
  linux-*)
    app=out/fairwhirl-$1.AppImage
    chmod +x "$app"
    starts "$app" || APPIMAGE_EXTRACT_AND_RUN=1 starts "$app"
    ;;
  windows-*)
    setup=out/fairwhirl-$1-setup.exe
    dir=$(cygpath "$LOCALAPPDATA")/Programs/Fairwhirl
    saves=$(cygpath "$APPDATA")/Fairwhirl
    mkdir -p "$saves" && echo kept >"$saves/kept.txt"
    # The second time is an update.
    for _ in 1 2; do
      "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
      starts "$dir/fairwhirl.exe"
      touch "$dir/assets/old.txt" 2>/dev/null || true
    done
    ls "$(cygpath "$APPDATA")/Microsoft/Windows/Start Menu/Programs/Fairwhirl.lnk"
    "$dir/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
    # It goes on by itself in the background.
    for _ in $(seq 60); do [ -e "$dir/fairwhirl.exe" ] || break; sleep 1; done
    [ ! -e "$dir/fairwhirl.exe" ] && grep -q kept "$saves/kept.txt"
    ;;
  macos*)
    at=$(mktemp -d)
    # Right after it was made the system may still be busy with it.
    for i in 1 2 3 4 5 6; do
      hdiutil attach out/fairwhirl-macos-arm64.dmg -nobrowse -readonly -mountpoint "$at" && break
      [ $i -lt 6 ] && sleep 10
    done
    [ -L "$at/Applications" ]
    cp -R "$at/Fairwhirl.app" /Applications/
    hdiutil detach "$at" || hdiutil detach -force "$at"
    codesign --verify --deep /Applications/Fairwhirl.app
    starts /Applications/Fairwhirl.app/Contents/MacOS/fairwhirl
    rm -r /Applications/Fairwhirl.app
    ;;
  *) echo "$1 cannot be started here" ;;
esac
