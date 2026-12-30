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

### Handheld mode

`--handheld`, or "Handheld" under Settings, Picture, is for small computers held in the hand: 1280x720, at most 30 frames a second at an even pace, the simplest picture and little memory. It changes no other setting. With small pictures beside the usual ones it needs less memory still and starts sooner, if the graphics can read ASTC:

```sh
cargo xtask phone assets assets-small
cargo run --release -- --handheld
```

Packing takes some ten minutes the first time. What was made is kept in `target/phone-kept`, or in the folder that `FAIRWHIRL_KEPT` names, and only what has changed is made again.

That bundle also holds the shaders of the lowest quality, finished as SPIR-V, because composing them takes a phone ten seconds. `crates/game/shaders.txt` lists them. After a change to materials, cameras or anything else that makes new variants, write the list again; the log says `not finished while packing` for each one that is missing. The game makes those itself, only later.

```sh
fairwhirl --headless --quality lowest --split --shaders list.txt --script "screen title; wait 3; quit"
cargo xtask shaders list.txt
```

Add `--pace` for a line every ten seconds with the time of a frame, the draws, the triangles and the memory.

### Without desktop parts

`cargo build --release -p fairwhirl --no-default-features` leaves out the window, controllers, sound, local time, launch monitors and the layout for upright pictures (`--features upright` brings that back). This program only draws pictures, with `--headless`. Another program can use the game as a library and bring its own parts: see `crates/game/src/platform.rs`.

## Packages

`cargo xtask package TARGET` builds the game and writes a folder and one file for players to `out/`. Add `--profile release` for a faster build that runs a little slower, or `--no-assets` to leave the assets out.

| Target | Build on | Result |
| --- | --- | --- |
| `linux-x86_64`, `linux-arm64` | Linux of the same kind, with [appimagetool](https://github.com/AppImage/appimagetool) | `.AppImage` |
| `windows-x86_64`, `windows-arm64` | Windows, with [Inno Setup 6](https://jrsoftware.org/isinfo.php) | `-setup.exe`, needs no extra DLLs |
| `windows-gnu` | Linux with `mingw-w64`, and `ISCC` set to a script that starts Inno Setup in Wine | the same for x86_64 |
| `macos` | macOS | `.dmg` with `Fairwhirl.app` |
| `android` | Linux, macOS or Windows | `.apk` for arm64, Android 9 and later |
| `ios` | macOS | `.ipa`, not signed |
| `ios-sim` | macOS on Apple silicon | `.zip` with an app for the simulator |

`.github/setup.sh` shows how the tools are fetched. `APPIMAGETOOL` and `APPIMAGE_RUNTIME` name them if they are not on the path. What players do with these files is in [install.md](install.md): keep it true.

Add the Rust target first, for example `rustup target add aarch64-linux-android`.

A Linux package needs a glibc at least as new as the one on the machine that built it.

### Android

Install the SDK command line tools and a JDK, then:

```sh
sdkmanager "platforms;android-35" "build-tools;35.0.0" "ndk;28.2.13676358"
export ANDROID_HOME=/path/to/sdk
cargo xtask package android
adb install out/fairwhirl-android.apk
```

`FAIRWHIRL_SMALLEST=1` packs the APK a little smaller and takes a quarter of an hour longer. CI does that for releases. There is no Gradle project. `packaging/android/Update.java` is the only Java in it: it hands a newer version to the installer of the system. The APK is signed with a test key. To use your own key set `FAIRWHIRL_KEYSTORE` and `FAIRWHIRL_KEYSTORE_PASS`.

In docker, with the image from `docker/Dockerfile` tagged `fairwhirl-dev`:

```sh
docker build -t fairwhirl-android --target android packaging/docker
```

### iPhone

The `.ipa` is not signed, so a phone will not take it as it is. Sign it with your own Apple account. For the simulator:

```sh
cargo xtask package ios-sim
xcrun simctl install booted out/fairwhirl-ios-simulator/Fairwhirl.app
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

When a building, wall or rock of a course has changed, run `cargo xtask solids FOLDER` too. It works out from the models what a ball cannot pass and writes `crates/content/data/solids.ron`.

## Releases

There is nothing to do by hand. When every job of a CI run on `main` is green, the packages of that run become a release of that commit. One failed or cancelled job, and there is none.

- **Version:** one more than the last release. To begin a new series, raise `version` in `Cargo.toml`, for example to `0.2.0`. `FAIRWHIRL_VERSION` tells the build, and `.github/version.sh` works it out.
- **Manual:** [manual.md](manual.md) describes what players see. A test compares its tables and names with the game; the words around them are yours to keep true.
- **Notes:** `.github/release-notes.md`. Keep the known faults true in the same commit that changes them.
- **Updates:** `publish` cuts the packages into pieces and writes `update.txt`, which the game reads, see `crates/update`. Pieces that an older release has are not uploaded again. **Never delete a release that has `fairwhirl-pieces.bin`:** newer ones refer to it. `publish` stops if such a piece is missing. Afterwards the release before gets the new one by itself on Linux and Windows, as a test. On a Mac only a small stand-in app updates itself in the tests, because Mac runners are scarce.
- **Courses to fetch:** `courses.json` in the top folder lists them. Upload the packed files to the release `courses` first, one new file for each version, then commit the list. `cargo xtask course list OUT FILE.fwcourse ...` names the files, writes the list and counts its number up. Name every course each time. It makes two files of each, for computers and for phones ([courses.md](courses.md#what-players-get)), draws all tees as on a phone and refuses a course that is too heavy; `FAIRWHIRL_PHONE` names the bundle for that, or it takes `assets-small`. Make the release with `gh release create courses --prerelease --latest=false`. `publish` checks that every file is there, signs the list and gives it out, see `.github/courses.sh`. That release is a prerelease and never the latest one, because players look for updates in the latest.
- **Key of the updates:** the secret `FAIRWHIRL_UPDATE_KEY`, an ed25519 key as PEM. The game knows its public half and that of a reserve key (`crates/update/src/keys.rs`). If it is lost, sign with the reserve key and put a new pair into the game.
- **Android key:** the secrets `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASS`. It has to stay the same for ever, or phones refuse the update. CI compares its fingerprint.
- **A rerun** never makes a second release, and never puts an older commit in front.

Before a push:

```sh
cargo xtask check
cargo xtask notices
cargo deny check licenses
```

### Trying an update

Set these while you build two versions with `cargo xtask package`, with another `FAIRWHIRL_VERSION` each. They then look at your own server and trust your own key and certificate. Never set them for a release.

- `FAIRWHIRL_TEST_RELEASES`: the address instead of `https://github.com/ericcurtin/fairwhirl/releases`
- `FAIRWHIRL_TEST_KEY`: the public key, base64
- `FAIRWHIRL_TEST_CERT`: the server's certificate (DER), base64
