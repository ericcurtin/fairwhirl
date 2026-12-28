// SPDX-License-Identifier: Apache-2.0
//! Somebody with a finger on the screen, a mouse or a keyboard, for scripts and tests. Like [`crate::pilot`] it looks at the
//! state of the game, but all it does is to touch, move and let go.
//!
//! ```text
//! finger aim 0.2 | finger swing 0.9 line=5 hold=0.6 | finger swipe 1 -0.5 | finger tap | finger play | finger play off
//! mouse swing 0.9 | mouse play | keys swing 0.9 | keys play | keys key ArrowUp 0.5 shift
//! ```

use crate::{
    app::{Hud, Profile, Round, Screen, Stage},
    play::{Game, input},
};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput, NativeKey, NativeKeyCode},
        mouse::MouseButtonInput,
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    window::{CursorMoved, PrimaryWindow},
};
use fairwhirl_core::{Club, swing::FULL};
use std::collections::VecDeque;

/// Where to after so many seconds, in shares of the height from where it went down. `None` lifts it.
type Step = (f32, Option<Vec2>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Finger,
    Mouse,
    Keys,
}

#[derive(Resource, Default)]
pub struct Finger {
    todo: VecDeque<Step>,
    clock: f32,
    from: Vec2,
    down: bool,
    by: By,
    /// Keys: seconds to wait, which one, down or up.
    keys: VecDeque<(f32, KeyCode, bool)>,
    auto: Option<Auto>,
}

#[derive(Default)]
struct Auto {
    stage: Option<Stage>,
    time: f32,
    did: u8,
    shots: u32,
}

impl Finger {
    pub fn busy(&self) -> bool {
        !(self.todo.is_empty() && self.keys.is_empty())
    }

    /// Down, a wait, and up through the ball. `reach` is the length of a full pull.
    fn swing(&mut self, power: f32, guide: f32, line: f32, hold: f32, reach: f32) {
        if self.by == By::Keys {
            // As much of the bar as it takes, and into the red for whoever would hold still.
            let share = if hold > 0.45 { 1.05 } else { (power / input::reach(guide as f64)).min(1.0) };
            let press = |wait: f32| [(wait, KeyCode::Space, true), (0.05, KeyCode::Space, false)];
            let late = line / 45.0;
            self.keys.extend(press(0.0));
            self.keys.extend(press((share / input::LOAD - 0.05).max(0.0)));
            self.keys.extend(press(input::FALL - 0.05 + late));
            return;
        }
        let flick = 0.16 * (0.45 + 0.55 * power);
        let side = power * line.to_radians().tan();
        // A little further, or a full pull would be one only just.
        let deep = if power >= 0.99 { 1.04 } else { power };
        self.todo.extend([
            (0.0, Some(Vec2::ZERO)),
            (0.5, Some(Vec2::Y * deep * reach)),
            (hold, Some(Vec2::Y * deep * reach)),
            (flick * 1.5, Some(Vec2::new(side * 1.5, deep - power * 1.5) * reach)),
            (0.03, None),
        ]);
    }

    /// Right and up are positive.
    fn swipe(&mut self, way: Vec2) {
        if self.by == By::Keys {
            let key = if way.x < 0.0 { KeyCode::ArrowLeft } else { KeyCode::ArrowRight };
            self.keys.extend([(0.0, key, true), (0.2 + 0.6 * way.x.abs(), key, false)]);
            return;
        }
        let to = Vec2::new(way.x, -way.y) * 0.28;
        self.todo.extend([(0.0, Some(Vec2::ZERO)), (0.25, Some(to)), (0.02, None)]);
    }

    /// Right and up are positive.
    fn aim(&mut self, way: Vec2) {
        self.todo.extend([(0.0, Some(Vec2::ZERO)), (0.4, Some(way * Vec2::new(1.0, -1.0))), (0.05, None)]);
    }

    fn tap(&mut self) {
        if self.by == By::Keys {
            self.keys.extend([(0.0, KeyCode::Enter, true), (0.06, KeyCode::Enter, false), (0.1, KeyCode::Enter, false)]);
            return;
        }
        self.todo.extend([(0.0, Some(Vec2::ZERO)), (0.06, None), (0.1, None)]);
    }

    /// A line of a script without its first word.
    pub fn order(&mut self, by: By, words: &[&str], reach: f32) -> bool {
        self.by = by;
        let num = |i: usize, or: f32| words.get(i).and_then(|w| w.parse().ok()).unwrap_or(or);
        let key = |k: &str, or: f32| words.iter().find_map(|w| w.strip_prefix(k)?.strip_prefix('=')?.parse().ok()).unwrap_or(or);
        match words.first().copied().unwrap_or_default() {
            // The mark, where the power is meant to be another: the bar of the keys is as long as that says.
            "swing" => self.swing(num(1, 1.0), key("guide", num(1, 1.0)), key("line", 0.0), key("hold", 0.12), reach),
            "swipe" => self.swipe(Vec2::new(num(1, 0.0), num(2, 0.0))),
            "tap" => self.tap(),
            "key" => match words.get(1).copied().and_then(key_named) {
                Some(k) => {
                    // For how long, and with Shift.
                    let shift = words.contains(&"shift").then_some(KeyCode::ShiftLeft);
                    self.keys.extend(shift.map(|s| (0.0, s, true)));
                    self.keys.extend([(0.0, k, true), (num(2, 0.06), k, false)]);
                    self.keys.extend(shift.map(|s| (0.0, s, false)));
                    self.keys.push_back((0.06, k, false));
                }
                None => return false,
            },
            "aim" => self.aim(Vec2::new(num(1, 0.0), num(2, 0.0))),
            "play" => self.auto = (words.get(1) != Some(&"off")).then(Auto::default),
            _ => return false,
        }
        true
    }
}

/// The keys that scripts press by name.
fn key_named(name: &str) -> Option<KeyCode> {
    use crate::play::binds::{REAL, TABLE};
    let all = TABLE.iter().flat_map(|r| r.keys).chain(REAL.iter().flat_map(|r| r.keys));
    all.copied().chain([KeyCode::BrowserBack]).find(|k| format!("{k:?}") == name)
}

/// Plays one hole after the other. Now and then with a boost, and with spin in the air.
fn play(f: &mut Finger, a: &mut Auto, g: &Game, r: &Round, reach: f32, dt: f32) {
    if a.stage != Some(g.stage) {
        *a = Auto { stage: Some(g.stage), shots: a.shots, ..default() };
    }
    a.time += dt;
    let full = g.club != Club::Putter;
    match g.stage {
        Stage::Flight if full && a.did == 0 && a.time > 0.5 => {
            // Back towards the flag, a little.
            let (ball, end) = g.live.as_ref().map_or(default(), |l| (l.before.xz(), l.end.xz()));
            let ahead = glam::DVec2::new(g.heading.sin(), -g.heading.cos());
            let miss = (g.map.pin - end).dot(glam::DVec2::new(-ahead.y, ahead.x));
            if a.shots.is_multiple_of(2) && end.distance(g.map.pin) < ball.distance(g.map.pin) * 0.3 {
                f.swipe(Vec2::X * (miss / 8.0).clamp(-1.0, 1.0) as f32);
            }
            a.did = 1;
        }
        Stage::Flight if a.time < 1.6 => {}
        Stage::Flyover | Stage::Flight | Stage::Rest | Stage::Replay if a.time > 0.8 => {
            f.tap();
            a.time = 0.0;
        }
        Stage::Aim if a.did == 0 && a.time > 1.2 && g.thinking.is_none() => {
            let guide = g.guide(r.turn) as f32;
            a.shots += 1;
            let hold = if full && guide as f64 >= FULL && a.shots % 3 == 1 { 0.6 } else { 0.12 };
            let play = g.play(r.turn);
            info!("shot {} {:?} from {:?}, {:.0} m left, power {guide:.2}", play.strokes + 1, g.club, play.lie, play.to_pin());
            f.swing(guide, guide, 0.0, hold, reach);
            (a.did, a.time) = (1, 0.0);
        }
        // It did not count.
        Stage::Aim if a.did == 1 && a.time > 6.0 => (a.did, a.time) = (0, 0.0),
        _ => {}
    }
}

pub fn act(
    mut f: ResMut<Finger>,
    time: Res<Time>,
    (screen, hud, me): (Res<State<Screen>>, Option<Res<Hud>>, Res<Profile>),
    (game, round): (Option<Res<Game>>, Option<Res<Round>>),
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut touches: MessageWriter<TouchInput>,
    (mut moves, mut buttons): (MessageWriter<CursorMoved>, MessageWriter<MouseButtonInput>),
    mut keyboard: MessageWriter<KeyboardInput>,
) {
    let f = &mut *f;
    let dt = time.delta_secs();
    if !f.busy()
        && *screen.get() == Screen::Play
        && hud.is_none_or(|h| !h.paused)
        && let Some(mut a) = f.auto.take()
    {
        if let (Some(g), Some(r)) = (&game, &round) {
            play(f, &mut a, g, r, me.settings.reach, dt);
        }
        f.auto = Some(a);
    }
    if !f.keys.is_empty() {
        f.clock += dt;
        while let Some(&(wait, key_code, down)) = f.keys.front().filter(|k| k.0 <= f.clock) {
            let state = if down { ButtonState::Pressed } else { ButtonState::Released };
            // As phones send it: what the key means, and nothing about where it is.
            let (key_code, logical_key) = if key_code == KeyCode::BrowserBack {
                (KeyCode::Unidentified(NativeKeyCode::Unidentified), Key::BrowserBack)
            } else {
                (key_code, Key::Unidentified(NativeKey::Unidentified))
            };
            let window = windows.single().map_or(Entity::PLACEHOLDER, |w| w.0);
            keyboard.write(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
            f.clock -= wait;
            f.keys.pop_front();
        }
        if f.keys.is_empty() {
            f.clock = 0.0;
        }
        return;
    }
    let Some(&(long, to)) = f.todo.front() else { return };
    // Free ground, clear of the buttons.
    let (window, size) = windows.single().map_or((Entity::PLACEHOLDER, Vec2::new(1280.0, 800.0)), |w| (w.0, w.1.size()));
    let start = Vec2::new(size.x * 0.66, size.y * 0.34);
    f.clock += dt;
    let k = if long > 0.0 { (f.clock / long).min(1.0) } else { 1.0 };
    let phase = match (to, f.down) {
        (Some(_), false) => TouchPhase::Started,
        (Some(_), true) => TouchPhase::Moved,
        (None, _) => TouchPhase::Ended,
    };
    let at = f.from.lerp(to.unwrap_or(f.from), k);
    let position = start + at * input::measure(size);
    let lifts = phase == TouchPhase::Ended;
    if f.down != to.is_some() || !lifts {
        let send = !lifts || k >= 1.0;
        // A hand that rests is not heard of.
        let still = phase == TouchPhase::Moved && to == Some(f.from);
        if send && !still {
            if f.by == By::Mouse {
                moves.write(CursorMoved { window, position, delta: None });
                if phase != TouchPhase::Moved {
                    let state = if lifts { ButtonState::Released } else { ButtonState::Pressed };
                    buttons.write(MouseButtonInput { button: MouseButton::Left, state, window });
                }
            } else {
                touches.write(TouchInput { phase, position, window, force: None, id: 1 });
            }
            f.down = !lifts;
        }
    }
    if k >= 1.0 {
        (f.clock, f.from) = (f.clock - long, if lifts { Vec2::ZERO } else { at });
        f.todo.pop_front();
        if f.todo.is_empty() {
            f.clock = 0.0;
        }
    }
}
