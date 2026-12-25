#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Prepares a CI machine: setup.sh linux|windows|mac|android [rust targets]
set -euo pipefail

case $1 in
  linux)
    sudo apt-get update
    sudo apt-get install -y --no-install-recommends pkg-config protobuf-compiler \
      libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libdbus-1-dev
    # Makes the AppImage.
    arch=$(uname -m)
    case $arch in
      x86_64) tool=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 runtime=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
      aarch64) tool=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158 runtime=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
    esac
    dir=${RUNNER_TEMP:-/tmp}
    curl -fsSL --retry 5 -o "$dir/appimagetool" "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$arch.AppImage"
    curl -fsSL --retry 5 -o "$dir/runtime" "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$arch"
    printf '%s  %s\n' "$tool" "$dir/appimagetool" "$runtime" "$dir/runtime" | sha256sum --check
    chmod +x "$dir/appimagetool"
    printf '%s\n' "APPIMAGETOOL=$dir/appimagetool" "APPIMAGE_RUNTIME=$dir/runtime" >>"${GITHUB_ENV:-/dev/null}"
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
