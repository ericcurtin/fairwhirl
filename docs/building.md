<!-- SPDX-License-Identifier: Apache-2.0 -->
# Building

You need Rust 1.97.1 or later from [rustup.rs](https://rustup.rs), git and `curl`.

| System | Also install |
| --- | --- |
| Debian, Ubuntu | `sudo apt install build-essential pkg-config protobuf-compiler libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libdbus-1-dev` |
| Windows | Visual Studio Build Tools with "Desktop development with C++", and `protoc` (`choco install protoc`) |
| macOS | Xcode, and `brew install protobuf` |

`protoc` is only needed for the launch monitor drivers that use Bluetooth. Android and iOS builds do not need it.

## Assets

Pictures, models and sounds are not in git. This fetches them into `./assets` and checks every file against `assets.toml`:

```sh
cargo xtask assets
```

- `cargo xtask assets --check` checks what you have.
- `cargo xtask assets --from FOLDER` uses a local copy.
- `FAIRWHIRL_ASSETS=FOLDER` makes the game read another folder.

## Run

```sh
cargo run --release
```

The game fills the screen. F11 or Alt+Enter (Control+Command+F on macOS) switch to a window and back, and `cargo run --release -- --windowed` starts in one.

`cargo run --release -- --help` lists the options. Tests need the assets, but no graphics card: `cargo test --workspace`. Without the assets, `FAIRWHIRL_NO_ASSETS=1 cargo test --workspace` leaves out the tests that need the models of the golfers.

## Packages

`cargo xtask package TARGET` builds the game and writes a folder and an archive to `out/`. Add `--profile release` for a faster build that runs a little slower, or `--no-assets` to leave the assets out.

| Target | Build on | Result |
| --- | --- | --- |
| `linux-x86_64`, `linux-arm64` | Linux of the same kind | `.tar.gz` |
| `windows-x86_64`, `windows-arm64` | Windows | `.zip`, no installer and no extra DLLs |
| `windows-gnu` | Linux with `mingw-w64` | the same for x86_64 |
| `macos` | macOS | `.zip` with `Fairwhirl.app` |
| `android` | Linux, macOS or Windows | `.apk` for arm64, Android 9 and later |
| `ios` | macOS | `.ipa`, not signed |
| `ios-sim` | macOS on Apple silicon | `.zip` with an app for the simulator |

Add the Rust target first, for example `rustup target add aarch64-linux-android`.

A Linux package needs a glibc at least as new as the one on the machine that built it.

### Android

Install the SDK command line tools and a JDK, then:

```sh
sdkmanager "platforms;android-35" "build-tools;35.0.0" "ndk;28.2.13676358"
export ANDROID_HOME=/path/to/sdk
cargo xtask package android
adb install out/fairwhirl-*-android-arm64.apk
```

There is no Gradle project. The APK is signed with a test key. To use your own key set `FAIRWHIRL_KEYSTORE` and `FAIRWHIRL_KEYSTORE_PASS`.

In docker, with the image from `docker/Dockerfile` tagged `fairwhirl-dev`:

```sh
docker build -t fairwhirl-android --target android packaging/docker
```

### iPhone

The `.ipa` is not signed, so a phone will not take it as it is. Sign it with your own Apple account. For the simulator:

```sh
cargo xtask package ios-sim
xcrun simctl install booted out/fairwhirl-*-ios-simulator-arm64/Fairwhirl.app
xcrun simctl launch booted io.github.ericcurtin.fairwhirl
```

## Films

```sh
cargo xtask capture DEMO out/film.mp4
```

This plays a demo script without a window and records it. It needs `ffmpeg` and a graphics card. The film has no sound. There are scripts in [demos](demos).

## Changing the asset bundle

```sh
cargo xtask assets --write FOLDER
cargo xtask bundle FOLDER out
```

The first command reads `tools/*/sources.toml`, writes `assets.toml` and names files without a source. `tools/packaging/leave_out.txt` lists files that are not shipped. The second packs new and changed files into the next archive (`assets-v2`, `assets-v3` and so on) and notes its checksum in `assets.toml`. Older archives stay as they are, so older commits still build. Upload the archive before you push. The same files always give the same archive.

## Before a release

```sh
cargo xtask check
cargo xtask notices
cargo deny check licenses
```

A tag such as `v0.1.0` that matches the version in `Cargo.toml` builds every package and publishes them with checksums.
