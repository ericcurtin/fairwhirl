# SPDX-License-Identifier: Apache-2.0
# Build, render and asset tools. Targets: dev (default), android.
FROM debian:trixie-slim AS dev
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl git unzip xz-utils zip build-essential pkg-config cmake clang lld mold \
    libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libx11-dev libxi-dev \
    libxcursor-dev libxrandr-dev libdbus-1-dev protobuf-compiler \
    mesa-vulkan-drivers vulkan-tools libvulkan1 libgl1 libegl1 \
    mingw-w64 ffmpeg blender python3-numpy python3-pil python3-scipy jq xvfb \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_INSTALL_ROOT=/usr/local
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --profile minimal --default-toolchain 1.97.1 \
      -c clippy -c rustfmt -t x86_64-pc-windows-gnu -t aarch64-linux-android -t aarch64-unknown-none \
    && ln -s /opt/cargo/bin/* /usr/local/bin/
RUN CARGO_HOME=/tmp/ch cargo install --locked cargo-deny cargo-ndk && rm -rf /tmp/ch
ENV CARGO_HOME=/cargo CARGO_TARGET_DIR=/target HOME=/tmp/home

FROM dev AS android
RUN apt-get update && apt-get install -y --no-install-recommends openjdk-21-jdk-headless && rm -rf /var/lib/apt/lists/*
ENV ANDROID_HOME=/opt/android ANDROID_NDK_HOME=/opt/android/ndk/28.2.13676358
RUN mkdir -p /opt/android/cmdline-tools && cd /tmp \
    && curl -fsSLo t.zip https://dl.google.com/android/repository/commandlinetools-linux-13114758_latest.zip \
    && unzip -q t.zip && mv cmdline-tools /opt/android/cmdline-tools/latest && rm t.zip \
    && yes | /opt/android/cmdline-tools/latest/bin/sdkmanager --licenses >/dev/null \
    && /opt/android/cmdline-tools/latest/bin/sdkmanager "platforms;android-35" "build-tools;35.0.0" "platform-tools" "ndk;28.2.13676358" >/dev/null
