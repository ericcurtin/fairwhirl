// SPDX-License-Identifier: Apache-2.0
//! Mouse, touch, controller and keyboard for the swing.
//!
//! A flick lasts about a sixth of a second, so samples need real times. On
//! Windows a thread reads the pointer a thousand times a second. Elsewhere the
//! moves that arrived since the last frame are spread over that frame.

use super::{
    Game, Motion,
    pointer::Fast,
    stick::{Pull, Stick},
};
use crate::{
    app::{Act, Book, Hud, Monitor, Profile, Round, SensorKind, Stage},
    pad::Pads,
};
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
    swing::{Sample, Strike, timed_strike},
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    finger: Option<u64>,
    /// Where the drag began, pixels.
    from: Vec2,
    last: Vec2,
    down: bool,
}

/// State of the swing with a button: hold to load, release, press again at the ball.
#[derive(Resource, Default)]
pub struct Keys {
    load: Option<f32>,
    fall: Option<(f32, f32)>,
    stick: Stick,
}

impl Keys {
    pub fn loading(&self) -> bool {
        self.load.is_some()
    }
    pub fn falling(&self) -> bool {
        self.fall.is_some()
    }
}

/// The longest pull of a stick or a button. The mark for the shot is at two thirds of it, so a
/// short putt has as much room for the thumb as a long drive.
pub fn reach(guide: f64) -> f32 {
    (guide as f32 * 1.6).clamp(0.2, 1.03)
}

/// Seconds from release to the ball in the swing with a button.
pub const FALL: f32 = 0.55;

/// Share of the longest pull that a held button of a controller adds in a second.
pub const LOAD: f32 = 0.8;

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
    pads: Res<Pads>,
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
        if g.stage == Stage::Swing && !matches!(g.motion, Motion::Down(..)) {
            g.motion = Motion::Address;
            g.go(Stage::Aim);
        }
        *k = default();
        return;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();

    // Keys that work at any time.
    if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]) {
        acts.write(Act::Pause);
    }
    let pad = |b: GamepadButton| pads.just(b);
    let menu = busy.as_ref().is_some_and(|b| b.1);
    if pad(GamepadButton::Start) || pad(GamepadButton::Select) {
        acts.write(Act::Pause);
    }
    let tapped = mouse.just_released(MouseButton::Left) || touches.iter().any(|t| t.phase == TouchPhase::Ended);
    let onward = keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) || pad(GamepadButton::South);
    if matches!(g.stage, Stage::Flyover | Stage::Flight | Stage::Rest | Stage::HoleOver | Stage::Replay) {
        let free = busy.as_ref().is_none_or(|b| !b.0);
        if (onward && !menu) || (tapped && free && g.stage != Stage::HoleOver && g.clock > 0.6) {
            acts.write(Act::Next);
        }
        // Up and down put the guessed club of a real shot right.
        if g.stage == Stage::Rest && g.guess.is_some() {
            // The shoulders and the directional buttons to the sides point to the arrows beside its name.
            let turn = |a, b| pad(a) || pad(b);
            if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW])
                || turn(GamepadButton::LeftTrigger, GamepadButton::DPadLeft)
            {
                acts.write(Act::HitWith(-1));
            }
            if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS])
                || turn(GamepadButton::RightTrigger, GamepadButton::DPadRight)
            {
                acts.write(Act::HitWith(1));
            }
            if pad(GamepadButton::DPadUp) {
                acts.write(Act::HitWith(0));
            }
        }
        if g.stage == Stage::Rest && hud.drop.is_some() && (keys.just_pressed(KeyCode::KeyX) || pad(GamepadButton::East)) {
            acts.write(Act::Drop);
        }
        if g.stage == Stage::Rest && pad(GamepadButton::West) {
            acts.write(Act::Replay);
        }
        if g.stage == Stage::Rest && pad(GamepadButton::North) {
            acts.write(Act::Mulligan);
        }
        g.gesture.cancel();
        g.pointer = default();
        *k = default();
        return;
    }

    // With a launch monitor the real club swings, except for putts on screen.
    let real = monitor.kind != SensorKind::Off
        && !(g.club == Club::Putter && round.rule.putting != fairwhirl_core::round::Putting::Real);

    // Aim, club and views.
    if g.stage == Stage::Aim && !g.gesture.active() && k.load.is_none() && !k.stick.on() {
        let press = |c: [KeyCode; 2]| keys.any_pressed(c);
        // The directional buttons turn when there is no shape to choose.
        let cross = if real || g.club == Club::Putter { pads.cross().x } else { 0.0 };
        let mut turn = 0.0f32;
        if press([KeyCode::ArrowLeft, KeyCode::KeyA]) {
            turn -= 1.0;
        }
        if press([KeyCode::ArrowRight, KeyCode::KeyD]) {
            turn += 1.0;
        }
        // A little on a stick is a little on the course.
        turn += cross + pads.left.x * pads.left.x.abs();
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
        if keys.just_pressed(KeyCode::KeyX) || hud.drop.is_some() && pad(GamepadButton::East) {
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
        if keys.just_pressed(KeyCode::KeyG) || hud.drop.is_none() && pad(GamepadButton::East) {
            acts.write(Act::Grid);
        }
        // The club of the last measured shot can still be put right.
        if let Some(q) = g.guess.filter(|_| real) {
            if pad(GamepadButton::DPadUp) {
                acts.write(Act::HitWith(if q.told { -1 } else { 0 }));
            }
            if pad(GamepadButton::DPadDown) {
                acts.write(Act::HitWith(1));
            }
        }
        let step = |a, b| keys.just_pressed(b) as i32 as f64 - keys.just_pressed(a) as i32 as f64;
        let (dx, dy) = (step(KeyCode::KeyQ, KeyCode::KeyE), step(KeyCode::KeyF, KeyCode::KeyR));
        let push = |a, b| pad(b) as i32 as f64 - pad(a) as i32 as f64;
        let (dx, dy) = if cross == 0.0 && !real && g.club != Club::Putter {
            let (x, y) =
                (push(GamepadButton::DPadLeft, GamepadButton::DPadRight), push(GamepadButton::DPadDown, GamepadButton::DPadUp));
            (dx + x, dy + y)
        } else {
            (dx, dy)
        };
        if dx != 0.0 || dy != 0.0 {
            acts.write(Act::Shape(g.intent.shape + dx * 0.25, g.intent.spin + dy * 0.25));
        }
    }
    if matches!(g.motion, Motion::Down(..)) || !matches!(g.stage, Stage::Aim | Stage::Swing) {
        return;
    }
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
        g.pointer = Pointer { finger, from: p, last: p, down: true };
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
    let full = reach(g.guide(round.turn));
    if !g.pointer.down && k.load.is_none() && k.fall.is_none() {
        let n = pads.path.len();
        for (i, v) in pads.path.iter().enumerate() {
            let t = now - dt as f64 * (1.0 - (i + 1) as f64 / n as f64);
            match k.stick.feed(t, *v) {
                Pull::Idle => {}
                Pull::At(pull, most) if most > 0.0 => {
                    let (pull, most) = (pull * full, most * full);
                    g.stage = Stage::Swing;
                    g.motion =
                        if pull > most - 0.08 * full { Motion::Back(pull) } else { Motion::Flick(1.0 - pull / most, most) };
                }
                Pull::At(..) => {}
                Pull::Off => {
                    g.motion = Motion::Address;
                    g.go(Stage::Aim);
                }
                Pull::Hit(s) => {
                    g.commit(Strike { power: s.power * full as f64, ..s }, None, style);
                    return;
                }
            }
        }
        if k.stick.on() {
            return;
        }
    }

    // One button, of the keyboard or a controller.
    let hold = keys.pressed(KeyCode::Space) || pads.pressed(GamepadButton::South);
    let push = keys.just_pressed(KeyCode::Space) || pad(GamepadButton::South);
    if push && !k.stick.on() && k.fall.is_none() && k.load.is_none() && !g.gesture.active() {
        k.load = Some(0.0);
    }
    if let Some(p) = &mut k.load {
        let by_pad = pads.pressed(GamepadButton::South);
        *p = (*p
            + dt * if by_pad {
                LOAD * full
            } else if g.club == Club::Putter {
                0.6
            } else {
                0.85
            })
        .min(1.06);
        let p = *p;
        g.motion = Motion::Back(p);
        g.stage = Stage::Swing;
        if !hold {
            k.fall = Some((0.0, p));
            k.load = None;
        }
        return;
    }
    if let Some((t, p)) = k.fall {
        let t = t + dt;
        k.fall = Some((t, p));
        g.motion = Motion::Flick((t / FALL * 0.9).min(0.92), p);
        if push || t > FALL + 0.35 {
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
