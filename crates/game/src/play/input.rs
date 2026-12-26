// SPDX-License-Identifier: Apache-2.0
//! Mouse, touch, controller and keyboard for the swing.
//!
//! A flick lasts about a sixth of a second, so samples need real times. On
//! Windows a thread reads the pointer a thousand times a second. Elsewhere the
//! moves that arrived since the last frame are spread over that frame.

use super::{Game, Motion, pointer::Fast};
use crate::app::{Act, Book, Hud, Monitor, Profile, Round, SensorKind, Stage};
use bevy::{
    input::{
        gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    window::{CursorMoved, PrimaryWindow},
};
use fairwhirl_core::{
    Club,
    swing::{Sample, timed_strike},
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    finger: Option<u64>,
    /// Where the drag began, pixels.
    from: Vec2,
    last: Vec2,
    down: bool,
    stick: bool,
}

/// State of the keyboard swing: hold to load, release, tap at the ball.
#[derive(Resource, Default)]
pub struct Keys {
    load: Option<f32>,
    fall: Option<(f32, f32)>,
}

/// Seconds from release to the ball in the keyboard swing.
const FALL: f32 = 0.55;

/// Set by the screens: the pointer is on a button, and the keys belong to a menu.
#[derive(Resource, Default)]
pub struct Busy(pub bool, pub bool);

pub fn read(
    game: Option<ResMut<Game>>,
    round: Option<Res<Round>>,
    hud: Res<Hud>,
    profile: Res<Profile>,
    book: Res<Book>,
    monitor: Res<Monitor>,
    busy: Option<Res<Busy>>,
    time: Res<Time<Real>>,
    window: Query<&Window, With<PrimaryWindow>>,
    (mouse, keys): (Res<ButtonInput<MouseButton>>, Res<ButtonInput<KeyCode>>),
    pads: Query<(Entity, &Gamepad)>,
    (mut moved, mut touched): (MessageReader<CursorMoved>, MessageReader<TouchInput>),
    mut k: ResMut<Keys>,
    mut acts: MessageWriter<Act>,
    mut held: Local<f32>,
    (fake, fast): (Option<ResMut<Fake>>, Option<ResMut<Fast>>),
) {
    let fast = fast.and_then(|mut f| f.take(time.last_update()?));
    let moves: Vec<Vec2> = moved.read().map(|m| m.position).collect();
    let touches: Vec<TouchInput> = touched.read().copied().collect();
    let (Some(mut g), Some(round)) = (game, round) else { return };
    if hud.paused {
        g.gesture.cancel();
        g.pointer = default();
        return;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();

    // Keys that work at any time.
    if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]) {
        acts.write(Act::Pause);
    }
    let pad = |b: GamepadButton| pads.iter().any(|(_, p)| p.just_pressed(b));
    if pad(GamepadButton::Start) {
        acts.write(Act::Pause);
    }
    let tapped = mouse.just_released(MouseButton::Left) || touches.iter().any(|t| t.phase == TouchPhase::Ended);
    let onward = keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) || pad(GamepadButton::South);
    if matches!(g.stage, Stage::Flyover | Stage::Flight | Stage::Rest | Stage::HoleOver | Stage::Replay) {
        let free = busy.as_ref().is_none_or(|b| !b.0);
        let menu = busy.as_ref().is_some_and(|b| b.1);
        if (onward && !menu) || (tapped && free && g.stage != Stage::HoleOver && g.clock > 0.6) {
            acts.write(Act::Next);
        }
        // Up and down put the guessed club of a real shot right.
        if g.stage == Stage::Rest && g.guess.is_some() {
            if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) || pad(GamepadButton::RightTrigger) {
                acts.write(Act::HitWith(-1));
            }
            if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) || pad(GamepadButton::LeftTrigger) {
                acts.write(Act::HitWith(1));
            }
        }
        g.gesture.cancel();
        g.pointer = default();
        (k.load, k.fall) = (None, None);
        return;
    }

    // Aim, club and views.
    if g.stage == Stage::Aim && !g.gesture.active() && k.load.is_none() {
        let press = |c: [KeyCode; 2]| keys.any_pressed(c);
        let stick = pads.iter().map(|(_, p)| p.left_stick().x).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
        let dpad = |b| pads.iter().any(|(_, p)| p.pressed(b));
        let mut turn = 0.0f32;
        if press([KeyCode::ArrowLeft, KeyCode::KeyA]) || dpad(GamepadButton::DPadLeft) {
            turn -= 1.0;
        }
        if press([KeyCode::ArrowRight, KeyCode::KeyD]) || dpad(GamepadButton::DPadRight) {
            turn += 1.0;
        }
        if stick.abs() > 0.2 {
            turn += stick;
        }
        // Starts fine, then speeds up.
        *held = if turn != 0.0 { *held + dt } else { 0.0 };
        if turn != 0.0 {
            let fine = if g.club == Club::Putter { 0.35 } else { 1.0 };
            acts.write(Act::Aim((turn * dt * fine * (3.0 + 22.0 * held.min(1.2))) as f64));
        }
        if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) || pad(GamepadButton::RightTrigger) {
            acts.write(Act::Club(-1));
        }
        if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) || pad(GamepadButton::LeftTrigger) {
            acts.write(Act::Club(1));
        }
        if keys.just_pressed(KeyCode::KeyX) {
            acts.write(Act::Drop);
        }
        if keys.just_pressed(KeyCode::KeyM) {
            acts.write(Act::Mulligan);
        }
        if keys.just_pressed(KeyCode::KeyV) || pad(GamepadButton::West) {
            acts.write(Act::View);
        }
        if keys.just_pressed(KeyCode::KeyC) || pad(GamepadButton::North) {
            acts.write(Act::Suggest);
        }
        if keys.just_pressed(KeyCode::KeyG) || pad(GamepadButton::East) {
            acts.write(Act::Grid);
        }
        let step = |a, b| keys.just_pressed(b) as i32 as f64 - keys.just_pressed(a) as i32 as f64;
        let (dx, dy) = (step(KeyCode::KeyQ, KeyCode::KeyE), step(KeyCode::KeyF, KeyCode::KeyR));
        if dx != 0.0 || dy != 0.0 {
            acts.write(Act::Shape(g.intent.shape + dx * 0.25, g.intent.spin + dy * 0.25));
        }
    }
    if matches!(g.motion, Motion::Down(..)) || !matches!(g.stage, Stage::Aim | Stage::Swing) {
        return;
    }
    // With a launch monitor the real club swings, except for putts on screen.
    let real = monitor.kind != SensorKind::Off
        && !(g.club == Club::Putter && round.rule.putting != fairwhirl_core::round::Putting::Real);
    if real {
        return;
    }
    let style = book.golfer(&round.players[round.turn].golfer).style;
    let height = window.single().map_or(800.0, |w| w.height());
    let scale = 1.0 / (height * profile.settings.reach);

    let mut samples: Vec<Sample> = Vec::new();
    let (mut began, mut ended) = (None, false);

    // Touch first: a finger owns the swing until it lifts.
    let mut points: Vec<Vec2> = Vec::new();
    for t in &touches {
        match t.phase {
            TouchPhase::Started if g.pointer.finger.is_none() && busy.as_ref().is_none_or(|b| !b.0) => {
                g.pointer.finger = Some(t.id);
                began = Some(t.position);
            }
            TouchPhase::Moved if g.pointer.finger == Some(t.id) => points.push(t.position),
            TouchPhase::Ended | TouchPhase::Canceled if g.pointer.finger == Some(t.id) => {
                points.push(t.position);
                ended = true;
            }
            _ => {}
        }
    }
    if g.pointer.finger.is_none() {
        if mouse.just_pressed(MouseButton::Left) && busy.as_ref().is_none_or(|b| !b.0) {
            began = window.single().ok().and_then(|w| w.cursor_position()).or(moves.first().copied());
        }
        if g.pointer.down {
            points.extend(&moves);
            ended = mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left);
        }
    }
    if let Some(p) = began {
        let finger = g.pointer.finger;
        g.pointer = Pointer { finger, from: p, last: p, down: true, stick: false };
        g.gesture.begin(Sample { t: now - dt as f64, x: 0.0, y: 0.0 });
    }
    if let (true, None, Some(spots)) = (g.pointer.down, g.pointer.finger, fast) {
        let dots = window.single().map_or(1.0, |w| w.scale_factor());
        for (ago, d) in spots {
            let d = d / dots * scale;
            samples.push(Sample { t: now - ago, x: d.x as f64, y: d.y as f64 });
        }
    } else if g.pointer.down {
        let n = points.len();
        for (i, p) in points.iter().enumerate() {
            let d = (*p - g.pointer.from) * scale;
            let t = now - dt as f64 * (1.0 - (i + 1) as f64 / n as f64);
            samples.push(Sample { t, x: d.x as f64, y: d.y as f64 });
            g.pointer.last = *p;
        }
    }

    // Controller: the right stick is the club.
    let stick = pads.iter().map(|(e, p)| (e, p.right_stick())).max_by(|a, b| a.1.length().total_cmp(&b.1.length()));
    if let Some((_, s)) = stick
        && !g.pointer.down
    {
        if !g.pointer.stick && s.y < -0.15 {
            g.pointer.stick = true;
            g.gesture.begin(Sample { t: now - dt as f64, x: 0.0, y: 0.0 });
        }
        if g.pointer.stick {
            samples.push(Sample { t: now, x: s.x as f64 * 0.6, y: -s.y as f64 * 1.02 });
            if s.length() < 0.08 && g.gesture.power() > 0.0 {
                ended = true;
            }
        }
    }

    // Keyboard.
    if keys.just_pressed(KeyCode::Space) && k.fall.is_none() && k.load.is_none() && !g.gesture.active() {
        k.load = Some(0.0);
    }
    if let Some(p) = &mut k.load {
        *p = (*p + dt * if g.club == Club::Putter { 0.6 } else { 0.85 }).min(1.06);
        let p = *p;
        g.motion = Motion::Back(p);
        g.stage = Stage::Swing;
        if !keys.pressed(KeyCode::Space) {
            k.fall = Some((0.0, p));
            k.load = None;
        }
        return;
    }
    if let Some((t, p)) = k.fall {
        let t = t + dt;
        k.fall = Some((t, p));
        g.motion = Motion::Flick((t / FALL * 0.9).min(0.92), p);
        if keys.just_pressed(KeyCode::Space) || t > FALL + 0.35 {
            let late = (t - FALL) as f64;
            k.fall = None;
            g.commit(timed_strike(p as f64, late), None, style);
        }
        return;
    }

    if let Some(mut f) = fake
        && !f.samples.is_empty()
    {
        if f.clock.is_none() {
            g.gesture.begin(f.samples[0]);
        }
        let t = f.clock.unwrap_or(0.0) + dt as f64;
        f.clock = Some(t);
        samples = f.samples.extract_if(.., |s| s.t <= t).collect();
    }

    let mut hit = None;
    for s in samples {
        if let Some(strike) = g.gesture.feed(s) {
            hit = Some(strike);
            break;
        }
    }
    if let Some(strike) = hit {
        g.pointer = default();
        g.commit(strike, None, style);
        return;
    }
    if g.gesture.active() {
        let (pull, power) = (g.gesture.pull() as f32, g.gesture.power() as f32);
        if ended {
            // Let go without a flick: no swing, no penalty.
            g.gesture.cancel();
            g.pointer = default();
            g.motion = Motion::Address;
            g.go(Stage::Aim);
        } else if power > 0.03 {
            g.stage = Stage::Swing;
            g.motion = if pull > power - 0.04 { Motion::Back(pull) } else { Motion::Flick(1.0 - pull / power.max(0.01), power) };
        }
    } else if ended {
        g.pointer = default();
    }
}

/// A swing from a script, sample by sample.
#[derive(Resource, Default)]
pub struct Fake {
    samples: Vec<Sample>,
    clock: Option<f64>,
}

impl Fake {
    /// `line` is degrees off straight, `tempo` how fast (above 0) or slow.
    pub fn swing(power: f64, line: f64, tempo: f64) -> Self {
        let mut samples = vec![Sample { t: 0.0, x: 0.0, y: 0.0 }];
        let ease = |k: f64| k * k * (3.0 - 2.0 * k);
        let down = 0.75;
        for i in 1..=60 {
            let k = i as f64 / 60.0;
            samples.push(Sample { t: down * k, x: 0.0, y: power * ease(k) });
        }
        let flick = 0.16 * (0.45 + 0.55 * power) / 2f64.powf(tempo);
        for i in 1..=24 {
            let k = i as f64 / 20.0;
            samples.push(Sample { t: down + 0.12 + flick * k, x: power * k * line.to_radians().tan(), y: power * (1.0 - k) });
        }
        Self { samples, clock: None }
    }
}

/// Short rumbles for the strike and the cup.
pub fn rumble(
    mut moments: MessageReader<super::Moment>,
    pads: Query<Entity, With<Gamepad>>,
    profile: Res<Profile>,
    mut out: MessageWriter<GamepadRumbleRequest>,
) {
    for m in moments.read() {
        let (weak, strong, ms) = match m {
            super::Moment::Strike { club: Club::Putter, .. } => (0.25, 0.0, 60),
            super::Moment::Strike { contact, .. } if contact.is_good() => (0.5, 0.7, 120),
            super::Moment::Strike { .. } => (0.9, 0.3, 220),
            super::Moment::Ball { event: fairwhirl_core::BallEvent::Holed, .. } => (0.6, 0.4, 260),
            _ => continue,
        };
        if !profile.settings.rumble {
            continue;
        }
        for gamepad in &pads {
            out.write(GamepadRumbleRequest::Add {
                gamepad,
                duration: Duration::from_millis(ms),
                intensity: GamepadRumbleIntensity { weak_motor: weak, strong_motor: strong },
            });
        }
    }
}
