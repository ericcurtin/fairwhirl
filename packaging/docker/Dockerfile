# SPDX-License-Identifier: Apache-2.0
# Tools for packages, on top of docker/Dockerfile (tagged fairwhirl-dev).
#   docker build -t fairwhirl-android --target android packaging/docker
#   docker build -t fairwhirl-wine --target wine packaging/docker
FROM fairwhirl-dev AS android
RUN apt-get update && apt-get install -y --no-install-recommends openjdk-21-jdk-headless && rm -rf /var/lib/apt/lists/*
RUN rustup target add aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim aarch64-pc-windows-msvc aarch64-unknown-linux-gnu
ENV ANDROID_HOME=/opt/android ANDROID_NDK_HOME=/opt/android/ndk/28.2.13676358
RUN mkdir -p $ANDROID_HOME/cmdline-tools && cd /tmp \
    && curl -fsSLo t.zip https://dl.google.com/android/repository/commandlinetools-linux-13114758_latest.zip \
    && unzip -q t.zip && mv cmdline-tools $ANDROID_HOME/cmdline-tools/latest && rm t.zip \
    && yes | $ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager --licenses >/dev/null \
    && $ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager "platforms;android-35" "build-tools;35.0.0" "ndk;28.2.13676358" >/dev/null

# Only to see that the Windows program starts.
FROM debian:trixie-slim AS wine
RUN apt-get update && apt-get install -y --no-install-recommends wine64 wine xvfb file && rm -rf /var/lib/apt/lists/*
ENV WINEDEBUG=-all WINEPREFIX=/tmp/wine
