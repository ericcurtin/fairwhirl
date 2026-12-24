# Fairwhirl

Arcade golf in 3D with real ball physics, written in Rust. Play with a mouse, touch, a controller or the keyboard, or hit real balls with a launch monitor.

No accounts, no ads, no purchases.

**Status: early development.** Nothing is playable yet. This list is kept true to what works.

## Phase 1: one finished course

- [x] Workspace and licence
- [x] Ball physics, checked against published carry figures
- [x] Rules, scoring and clubs
- [x] First 18-hole course: a sunny coastal resort (land and layout, checked by a bot)
- [x] Course rendering: terrain, water, sky, plants, village (first version)
- [ ] Three golfers and a caddie
- [ ] Swing with mouse, touch, controller and keyboard
- [x] Launch monitor drivers (see [docs/sensors.md](docs/sensors.md); not yet tried with a real device)
- [ ] Launch monitor play inside the game
- [ ] Putting options, including no putting
- [ ] Rings, levels, streaks and achievements
- [ ] Menus, HUD, scorecard and settings
- [ ] Builds for Linux, Windows, macOS, Android and iOS

## Layout

| Path | What it holds |
| --- | --- |
| `crates/core` | Rules, scoring, clubs, ball physics, progress. No engine. |
| `crates/content` | Courses, golfers and achievements as data |
| `crates/sensors` | Launch monitor input. No engine. |
| `crates/game` | The game, built on Bevy |
| `crates/xtask` | Assets, packaging, capture and checks |

The repository holds no images, audio, models or other binary files.

## Licence

Apache-2.0. See `LICENSE`.

Fairwhirl is an independent project. It is not affiliated with Garmin or GSPro. Product names belong to their owners.
