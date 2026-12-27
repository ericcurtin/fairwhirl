# Fairwhirl

Arcade golf in 3D with real ball physics, written in Rust. Play with a mouse, touch, a controller or the keyboard, or hit real balls with a launch monitor.

No accounts, no ads, no purchases.

**[The manual](docs/manual.md)**: how to play, the golfers, every hole with a tip, records, and playing with your real clubs.

**Download and play** ([how to install it, step by step](docs/install.md))

| System | Download |
| --- | --- |
| Windows 10 and 11 | [Setup](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-x86_64-setup.exe) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-arm64-setup.exe) |
| Mac with M1 or later | [Disk image](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-macos-arm64.dmg) |
| Linux | [AppImage](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-x86_64.AppImage) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-arm64.AppImage) |
| Android 9 and later | [APK](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-android.apk) |
| iPhone and iPad | [Unsigned app](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-ios-unsigned.ipa), cannot be installed directly |

![Saige Marinac on the 2nd tee of Porto Velara](https://github.com/ericcurtin/fairwhirl/releases/download/progress/2026-12-26-0230-tee.jpg)

More pictures: [progress](https://github.com/ericcurtin/fairwhirl/releases/tag/progress).

**Status: early development.** All 18 holes can be played. Every change that passes all tests becomes a [release](https://github.com/ericcurtin/fairwhirl/releases) by itself, with notes on known faults and what is untested. To build from the source, see [docs/building.md](docs/building.md). This list is kept true to what works.

## Phase 1: one finished course

- [x] Workspace and licence
- [x] Ball physics, checked against published carry figures
- [x] Rules, scoring and clubs
- [x] First 18-hole course: a sunny coastal resort (land and layout, checked by a bot)
- [x] Course rendering: terrain, water, sky, plants, village (first version)
- [x] Three golfers and a caddie
- [x] Swing with mouse, touch, controller and keyboard (touch and controller not yet tried on real hardware)
- [x] The whole game with a controller alone, from the name to the last card (see [docs/controller.md](docs/controller.md); tried by a script, not yet with a real one, and not on Android and iOS)
- [x] Launch monitor drivers (see [docs/sensors.md](docs/sensors.md); a round with real balls was played with an Approach R10 on Windows 11; nobody has checked how exact it is)
- [x] Launch monitor play inside the game
- [x] Putting options, including no putting
- [x] Rings, levels, streaks and achievements
- [x] Named players on one device, each with their own records, history, medals and settings; group rounds, comparison and leaderboards
- [x] Personal bests for every hole, course and club, celebrated the moment they are set
- [x] Three tees on every course, with scores kept apart
- [x] Realistic ball flight for launch monitor play, with full shot data on screen
- [x] Menus, HUD, scorecard and settings
- [x] Builds for Linux, Windows, macOS, Android and iOS (played on Linux and Windows; tried once on an Android phone, where it was slow and ran out of memory; never on macOS or iOS)

## Layout

| Path | What it holds |
| --- | --- |
| `crates/core` | Rules, scoring, clubs, ball physics, progress. No engine, no operating system. |
| `crates/content` | Courses, golfers and achievements as data |
| `crates/sensors` | Launch monitor input. No engine. |
| `crates/game` | The game, built on Bevy |
| `crates/xtask` | Assets, packaging, capture and checks |

The repository holds no images, audio, models or other binary files.

## Licence

Apache-2.0. See `LICENSE`.

Fairwhirl is an independent project. It is not affiliated with Garmin or any other maker of launch monitors or golf programs. Product names belong to their owners.
