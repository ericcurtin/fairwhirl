#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Prepares a CI machine: setup.sh linux|windows|mac|android [rust targets]
set -euo pipefail

case $1 in
  linux)
    sudo apt-get update
    sudo apt-get install -y --no-install-recommends pkg-config protobuf-compiler \
      libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libdbus-1-dev
    ;;
  windows) choco install protoc -y --no-progress ;;
  mac) brew install protobuf ;;
  android)
    ndk=28.2.13676358
    # `yes` ends with an error when the reader stops.
    (yes || true) | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
      "platforms;android-35" "build-tools;35.0.0" "ndk;$ndk" >/dev/null
    echo "ANDROID_NDK_HOME=$ANDROID_HOME/ndk/$ndk" >>"$GITHUB_ENV"
    ;;
esac

rustup toolchain install "$RUST" --profile minimal --component clippy,rustfmt
rustup default "$RUST"
[ $# -lt 2 ] || rustup target add "${@:2}"
