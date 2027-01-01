# Fairwhirl

**Big swings. Real physics. Sea views.**

![The 18th tee of Porto Velara in the evening](https://github.com/ericcurtin/fairwhirl/releases/download/progress/2026-12-26-2118-sunset.jpg)

Golf in 3D on a cliff above the sea. Pull down, flick up, and watch the ball go: over the harbour, past the bell tower, and into the bunker you swore you would miss.

- **Easy to start, hard to put down.** One move for the swing. Then a slanted flick for the curve, a held breath for the power boost, and a swipe to spin the ball while it flies.
- **Fourteen golfers with a story.** Juno measures everything. Saige films everything. Crappy Gilmoor played hockey for fourteen years, and it shows. Odalys steered a ferry for forty-one. Pim mends clocks, and swings like one. Desmond sings opera, Baz shears sheep, Xiulan grows tea, Marisol came from the wrestling ring, and Ignatius makes the ball vanish. Liger Goods wants one last win, and Cory Gilroy will tell you about his. Anjali builds bridges. Teuvo says nothing.
- **Real physics.** Wind, slope, spin, bounce and lie are worked out for every shot, and checked against published numbers.
- **Your own clubs, too.** Hit real balls into a [launch monitor](docs/sensors.md), and they fly here as they were measured.
- **A cup to win.** Three days against a field about as good as you, with a board that moves at every hole.
- **Friends on one device.** Up to eight take turns, alone or in teams, each with their own records, medals and level.
- **No accounts, no adverts, nothing to buy.** Everything stays on your device.

## Download

| System | Download |
| --- | --- |
| Windows 10 and 11 | [Setup](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-x86_64-setup.exe) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-arm64-setup.exe) |
| Mac with M1 or later | [Disk image](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-macos-arm64.dmg) |
| Linux | [AppImage](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-x86_64.AppImage) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-arm64.AppImage) |
| Android 9 and later | [APK](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-android.apk) |
| iPhone and iPad | [Unsigned app](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-ios-unsigned.ipa), cannot be installed directly |

[How to install it, step by step](docs/install.md). It is early days: each [release](https://github.com/ericcurtin/fairwhirl/releases/latest) lists its known faults.

## Play

| | Swing | Aim |
| --- | --- | --- |
| Finger or mouse | Pull down, flick up | Drag to the side |
| Keyboard | Space three times: start, power, strike | Left and right |
| Controller | Left stick down, then up | Directional buttons |

The lesson in the game takes a few minutes. **[The manual](docs/manual.md)** has the rest: every control, the golfers, the courses, and a tip for each hole.

More pictures are in the [progress album](https://github.com/ericcurtin/fairwhirl/releases/tag/progress).

## What works

- [x] One complete course of 18 holes in the game, with three tees, and [more to fetch](docs/manual.md#the-courses): press **Courses** on the first page, then **Get**. After that they play without a network
- [x] Fourteen golfers, five caddies, and crowds that know when to be quiet
- [x] Swing with finger, mouse, keyboard or controller: power boost, draw and fade, spin in the air, five kinds of shot
- [x] A lesson, stroke play, practice, and rounds for up to eight players
- [x] Six putting rules, from auto-putt to real putts
- [x] Rings, levels, weekly challenges and medals
- [x] Personal bests for every hole, course and club, celebrated the moment they fall
- [x] Good shots set off a show in comic style, from a small pop to flying pigs; **Shot effects** in the settings turns it down or off
- [x] Phones upright for one hand, or sideways, as a launch monitor wants it
- [x] Launch monitors, directly or through a connector program, with all numbers on the screen

| Tried on | |
| --- | --- |
| Windows, Intel or AMD | Played, also with real balls and an Approach R10. Nobody has checked how exact that is |
| Linux, Intel or AMD | Played |
| Linux, ARM | Whole holes played by a script |
| Android | Whole holes on one phone, a Redmi 13, held sideways: mostly 30 pictures a second, not always smooth. Upright is not measured yet |
| Mac, iPhone, iPad, Windows on ARM | It builds and starts in our tests on Mac and Windows. Nobody has played it there yet |
| Controllers | Whole rounds by a script. Nobody has tried a real one yet. Not on Android and iOS |

If you try one of these, please [tell us](https://github.com/ericcurtin/fairwhirl/issues).

## For developers

Written in Rust with the [Bevy](https://bevy.org) engine. [docs/building.md](docs/building.md) says how to build it. Every change that passes all tests becomes a release by itself.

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
