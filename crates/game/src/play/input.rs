// SPDX-License-Identifier: Apache-2.0
//! Mouse, touch, controller and keyboard for the swing.
//!
//! A flick lasts about a sixth of a second, so samples need real times. On
//! Windows a thread reads the pointer a thousand times a second. Elsewhere the
//! moves that arrived since the last frame are spread over that frame.
//!
//! A drag to a side aims, a drag down swings. In the air a swipe turns the ball, a tap skips the rest of the flight.

use super::{
    Game, Moment, Motion, Push,
    binds::{Do, Hands},
    pointer::Fast,
    stick::{Pull, Stick},
};
use crate::{
    app::{Act, Book, Hud, Monitor, Profile, Round, Scheme, SensorKind, Stage},
    camera::Eye,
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
    swing::{FULL, Sample, Strike, timed_strike},
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    finger: Option<u64>,
    /// Where the drag began, pixels.
    from: Vec2,
    last: Vec2,
    down: bool,
    /// It has gone too far for a tap.
    swiped: bool,
    /// It turns the aim, up to the end.
    aims: bool,
}

impl Pointer {
    pub fn down(&self) -> bool {
        self.down
    }
}

/// The side of the window that a finger's way is measured by: a swing is as long upright as sideways.
pub fn measure(size: Vec2) -> f32 {
    if crate::turn::OPEN { size.min_element() } else { size.y }
}

/// Pixels that a finger may slip during a tap, in the measure of a screen 800 high.
const SLIP: f32 = 14.0;
/// Degrees that a drag to a side as long as the screen is high turns the aim.
const SWEEP: f32 = 45.0;
/// Share of the height of the screen that a swipe goes to use up all the spin in the air.
const SWIPE: f32 = 0.28;

/// The bar of a swing with a button.
#[derive(Clone, Copy, Debug)]
enum Bar {
    /// It fills. How far, past 1 in the red, seconds, and whether the button is still down.
    Load(f32, f32, bool),
    /// It empties: seconds, the power and the boost.
    Fall(f32, f32, f32),
}

/// State of the swing with a stick or a button.
#[derive(Resource, Default)]
pub struct Keys {
    bar: Option<Bar>,
    stick: Stick,
    /// The button pressed on the way back, for the boost.
    taps: u8,
    /// The stick has been at rest since it was last pushed up.
    ready: bool,
    /// Seconds that a direction for the spin in the air is held.
    turning: f32,
    /// Seconds that the target has been moving.
    moving: f32,
}

impl Keys {
    pub fn loading(&self) -> bool {
        matches!(self.bar, Some(Bar::Load(..)))
    }
    pub fn falling(&self) -> bool {
        matches!(self.bar, Some(Bar::Fall(..)))
    }
    pub fn busy(&self) -> bool {
        self.bar.is_some() || self.stick.on()
    }
}

/// The longest pull of a stick or a button. The mark for the shot is at two thirds of it, so a
/// short putt has as much room for the thumb as a long drive.
pub fn reach(guide: f64) -> f32 {
    (guide as f32 * 1.6).clamp(0.2, 1.0)
}

/// Seconds from the second press to the ball in the swing with a button.
pub const FALL: f32 = 0.6;
/// How much of the longest pull the bar fills in a second.
pub const LOAD: f32 = 0.85;
/// The red end of the bar, past a full swing.
const RED: f32 = 0.12;
/// A button held for longer than this is let go at the mark instead of pressed again.
const LONG: f32 = 0.28;
/// How often to press for the whole boost.
const TAPS: u8 = 3;
/// How long the meter shows the way to swing.
pub const NUDGED: f32 = 2.4;
/// What one press turns the ball in the air, and what holding it does in a second.
const NUDGE: f64 = 0.25;
const LEAN: f64 = 1.2;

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
    (window, eye): (Query<&Window, With<PrimaryWindow>>, Query<&GlobalTransform, With<Eye>>),
    (mouse, keys): (Res<ButtonInput<MouseButton>>, Res<ButtonInput<KeyCode>>),
    pads: Res<Pads>,
    (mut moved, mut touched): (MessageReader<CursorMoved>, MessageReader<TouchInput>),
    mut k: ResMut<Keys>,
    (mut acts, mut moments): (MessageWriter<Act>, MessageWriter<Moment>),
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
        g.bar = None;
        *k = default();
        return;
    }
    if super::rival::his(&round) && matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight) {
        // His shot can be watched or skipped.
        let hands = Hands { keys: &keys, pads: &pads, with: profile.settings.with, real: false };
        if hands.just(Do::Next) {
            acts.write(Act::Next);
        }
        if hands.just(Do::Menu) || pads.just(GamepadButton::Select) {
            acts.write(Act::Pause);
        }
        g.gesture.cancel();
        (g.pointer, g.bar) = (default(), None);
        *k = default();
        return;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();

    // Keys that work at any time.
    let with = profile.settings.with;
    let hands = Hands { keys: &keys, pads: &pads, with, real: round.real() };
    let pad = |b: GamepadButton| pads.just(b);
    let menu = busy.as_ref().is_some_and(|b| b.1);
    if hands.just(Do::Menu) || pad(GamepadButton::Select) {
        acts.write(Act::Pause);
    }
    if round.real() {
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let putter = if shift { Act::OtherRule } else { Act::Putter };
        let all = [
            (Do::Putter, putter),
            (Do::Fly, Act::Fly),
            (Do::Green, Act::Green),
            (Do::Card, Act::Pause),
            (Do::Help, Act::Help),
            (Do::Hide, Act::Hide),
            (Do::Pin, Act::Sign),
        ];
        let hole = hands.step(Do::Hole);
        if hole != 0 {
            acts.write(Act::Hole(hole));
        }
        acts.write_batch(all.into_iter().filter(|(what, _)| hands.key(*what)).map(|(_, a)| a));
    }
    let tapped = mouse.just_released(MouseButton::Left) || touches.iter().any(|t| t.phase == TouchPhase::Ended);
    let height = window.single().map_or(800.0, |w| measure(w.size()));
    let free = busy.as_ref().is_none_or(|b| !b.0);
    let mut onward = hands.just(Do::Next);
    let swiped = g.stage == Stage::Flight && {
        // From behind the green right and left are the other way round.
        let ahead = g.live.as_ref().map_or(Vec3::NEG_Z, |l| Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32));
        let back = eye.single().is_ok_and(|e| e.forward().dot(ahead) < 0.0);
        let mut points: Vec<(Vec2, bool)> = Vec::new();
        for t in &touches {
            match t.phase {
                TouchPhase::Started if g.pointer.finger.is_none() && free => {
                    g.pointer = Pointer { finger: Some(t.id), from: t.position, last: t.position, down: true, ..default() };
                }
                TouchPhase::Moved | TouchPhase::Ended if g.pointer.finger == Some(t.id) => {
                    points.push((t.position, t.phase == TouchPhase::Ended));
                }
                TouchPhase::Canceled if g.pointer.finger == Some(t.id) => g.pointer = default(),
                _ => {}
            }
        }
        if g.pointer.finger.is_none() {
            if mouse.just_pressed(MouseButton::Left) && free {
                let at = window.single().ok().and_then(|w| w.cursor_position()).or(moves.first().copied()).unwrap_or_default();
                g.pointer = Pointer { finger: None, from: at, last: at, down: true, ..default() };
            }
            if g.pointer.down {
                points.extend(moves.iter().map(|m| (*m, false)));
                if !mouse.pressed(MouseButton::Left) {
                    points.push((points.last().map_or(g.pointer.last, |p| p.0), true));
                }
            }
        }
        let n = points.len();
        let mut any = false;
        for (i, (p, up)) in points.into_iter().enumerate() {
            let ago = dt as f64 * (1.0 - (i + 1) as f64 / n as f64);
            if p.distance(g.pointer.from) > SLIP * height / 800.0 && !g.pointer.swiped {
                g.pointer.swiped = true;
                moments.write(Moment::Twist);
            }
            if g.pointer.swiped {
                let d = (p - g.pointer.last) / (height * SWIPE) * if back { -1.0 } else { 1.0 };
                g.push(Push { ago, way: glam::DVec2::new(d.x as f64, -d.y as f64) });
                g.pointer.last = p;
            }
            if up {
                any = g.pointer.swiped;
                g.pointer = default();
            }
        }
        // A direction and the button, or the arrow keys: a press is a little, holding them goes on.
        let held = hands.held(Do::Turn);
        let lean = if pads.left.length() > 0.3 { pads.left } else { Vec2::ZERO };
        let by_pad = lean != Vec2::ZERO && pads.pressed(GamepadButton::South);
        let way = if by_pad { lean } else { held };
        if lean != Vec2::ZERO && hands.button(Do::Turn) {
            onward = false;
        }
        if way == Vec2::ZERO {
            k.turning = 0.0;
        } else {
            let first = k.turning == 0.0 || by_pad && hands.button(Do::Turn) || !by_pad && hands.key(Do::Turn);
            if first {
                moments.write(Moment::Twist);
            }
            let much = if first {
                NUDGE
            } else if k.turning > 0.2 {
                LEAN * dt as f64
            } else {
                0.0
            };
            let way = way.normalize().as_dvec2() * much * if back { -1.0 } else { 1.0 };
            g.push(Push { ago: dt as f64, way });
            k.turning += dt;
        }
        any
    };
    if matches!(g.stage, Stage::Flyover | Stage::Flight | Stage::Rest | Stage::HoleOver | Stage::Replay) {
        if (onward && !menu) || (tapped && !swiped && free && g.stage != Stage::HoleOver && g.clock > 0.6) {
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
        if g.stage == Stage::Rest && hud.drop.is_some() && hands.just(Do::Drop) {
            acts.write(Act::Drop);
        }
        if g.stage == Stage::Rest && hands.just(Do::Replay) {
            acts.write(Act::Replay);
        }
        if g.stage == Stage::Rest && hands.just(Do::Mulligan) {
            acts.write(Act::Mulligan);
        }
        g.gesture.cancel();
        if g.stage != Stage::Flight {
            g.pointer = default();
        }
        g.bar = None;
        *k = Keys { turning: k.turning, ..default() };
        return;
    }

    // Somebody putts wherever they like and says how many it were: nobody swings here.
    if g.counts(&round) {
        let by = hands.step(Do::Club) + hands.step(Do::Aim);
        if by != 0 && !menu {
            acts.write(Act::Club(-by.signum()));
        }
        if onward && !menu {
            acts.write(Act::Next);
        }
        g.gesture.cancel();
        (g.pointer, g.bar) = (default(), None);
        *k = default();
        return;
    }

    // With a launch monitor the real club swings, except for putts on screen.
    let real = monitor.kind != SensorKind::Off
        && round.real()
        && !(g.club == Club::Putter && round.rule().putting != fairwhirl_core::round::Putting::Real);

    // The button alone does not swing with a stick: the meter shows what does.
    g.nudge = (g.nudge - dt).max(0.0);
    if with == Scheme::Left
        && !real
        && !menu
        && g.stage == Stage::Aim
        && !k.stick.on()
        && k.bar.is_none()
        && hands.button(Do::Boost)
    {
        g.nudge = NUDGED;
        moments.write(Moment::Twist);
    } else if g.stage == Stage::Swing {
        g.nudge = 0.0;
    }

    // Aim, club and views.
    if g.stage == Stage::Aim && !g.gesture.active() && k.bar.is_none() && !k.stick.on() {
        // The directional buttons turn when there is no shape to choose.
        let plain = real || g.club == Club::Putter;
        let cross = if plain || with == Scheme::Left { pads.cross().x } else { 0.0 };
        let mut turn = hands.held(Do::Aim).x + cross;
        if with != Scheme::Left || real {
            // A little on a stick is a little on the course.
            turn += pads.left.x * pads.left.x.abs();
        }
        // Starts fine, then speeds up.
        *held = if turn != 0.0 { *held + dt } else { 0.0 };
        if turn != 0.0 {
            let fine = if g.club == Club::Putter { 0.35 } else { 1.0 };
            acts.write(Act::Aim((turn * dt * fine * (3.0 + 22.0 * held.min(1.2))) as f64));
        }
        let side = hands.step(Do::Side);
        if side != 0 {
            acts.write(Act::Side(side));
        }
        // Up and down of them move the target, and so do up and down of the keys with Shift.
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let way = hands.held(Do::Far).x * shift as i32 as f32 + if with == Scheme::Left && !real { pads.cross().y } else { 0.0 };
        k.moving = if way != 0.0 { k.moving + dt } else { 0.0 };
        if way != 0.0 {
            let pace = if g.club == Club::Putter { 1.5 } else { 8.0 + 30.0 * k.moving.min(1.2) };
            acts.write(Act::Far((way * dt * pace) as f64));
        }
        if hands.just(Do::Kind) && !round.real() {
            acts.write(if g.club == Club::Putter { Act::Preview } else { Act::Kind });
        } else if hands.key(Do::Preview) {
            acts.write(Act::Preview);
        }
        let club = if shift { 0 } else { hands.step(Do::Club) };
        if club != 0 {
            acts.write(Act::Club(-club.signum()));
        }
        if hands.key(Do::Drop) || hud.drop.is_some() && hands.button(Do::Drop) {
            acts.write(Act::Drop);
        }
        if hands.key(Do::Mulligan) {
            acts.write(Act::Mulligan);
        }
        // Pushed up, once for each time.
        let up = with == Scheme::Left && pads.left.y > 0.75 && pads.left.x.abs() < 0.5;
        if hands.just(Do::Look) || up && k.ready {
            acts.write(Act::View);
        }
        k.ready = pads.left.length() < 0.1 || k.ready && !up;
        if hands.just(Do::Caddie) {
            acts.write(Act::Suggest);
        }
        if hands.key(Do::Slope) || hud.drop.is_none() && hands.button(Do::Slope) {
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
        let key = |a, b| keys.just_pressed(b) as i32 as f64 - keys.just_pressed(a) as i32 as f64;
        let [left, right, low, high] = super::binds::find(Do::Shape).keys else { return };
        let mut by = glam::DVec2::new(key(*left, *right), key(*low, *high)) * 0.25;
        if !plain {
            if with == Scheme::Left {
                by += pads.right.as_dvec2() * dt as f64 * 1.6;
            } else {
                let push = |a, b| pad(b) as i32 as f64 - pad(a) as i32 as f64;
                let side = push(GamepadButton::DPadLeft, GamepadButton::DPadRight);
                by += glam::DVec2::new(side, push(GamepadButton::DPadDown, GamepadButton::DPadUp)) * 0.25;
            }
            if hands.just(Do::Straight) {
                by = -glam::DVec2::new(g.intent.shape, g.intent.spin);
            }
        }
        if by != glam::DVec2::ZERO {
            acts.write(Act::Shape(g.intent.shape + by.x, g.intent.spin + by.y));
        }
    }
    if matches!(g.motion, Motion::Down(..)) || !matches!(g.stage, Stage::Aim | Stage::Swing) {
        return;
    }
    if real {
        return;
    }
    let style = book.golfer(&round.players[round.turn].golfer).style;
    let scale = 1.0 / (height * profile.settings.reach);

    let mut samples: Vec<Sample> = Vec::new();
    let (mut began, mut ended, mut cancelled) = (None, false, false);
    // With three clicks the first one counts when it is let go, for until then it can still become a drag that aims.
    // The other two count at once: they are about time.
    let clicks = with == Scheme::Clicks;
    let timed = clicks && k.bar.is_some();
    let mut click = timed && free && mouse.just_pressed(MouseButton::Left);

    // Touch first: a finger owns the swing until it lifts.
    let mut points: Vec<Vec2> = Vec::new();
    for t in &touches {
        match t.phase {
            TouchPhase::Started if timed => click |= free,
            TouchPhase::Started if g.pointer.finger.is_none() && free => {
                g.pointer.finger = Some(t.id);
                began = Some(t.position);
            }
            TouchPhase::Moved if g.pointer.finger == Some(t.id) => points.push(t.position),
            TouchPhase::Ended | TouchPhase::Canceled if g.pointer.finger == Some(t.id) => {
                points.push(t.position);
                (ended, cancelled) = (true, t.phase == TouchPhase::Canceled);
            }
            _ => {}
        }
    }
    if g.pointer.finger.is_none() && !timed {
        if mouse.just_pressed(MouseButton::Left) && free {
            began = window.single().ok().and_then(|w| w.cursor_position()).or(moves.first().copied());
        }
        if g.pointer.down {
            points.extend(&moves);
            ended = mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left);
        }
    }
    if let Some(p) = began {
        let finger = g.pointer.finger;
        g.pointer = Pointer { finger, from: p, last: p, down: true, ..default() };
        if !clicks {
            g.gesture.begin(Sample { t: now - dt as f64, x: 0.0, y: 0.0 });
        }
    }
    // The first bit of the way says what it is going to be.
    let gone = points.last().map_or(Vec2::ZERO, |p| *p - g.pointer.from);
    let begins = g.stage == Stage::Aim && g.pointer.down && !g.pointer.aims && g.gesture.power() < 0.12;
    let slip = SLIP * height / 800.0;
    g.pointer.swiped |= clicks && points.iter().any(|p| p.distance(g.pointer.from) > slip);
    if begins && gone.x.abs() > slip && (clicks || gone.x.abs() > gone.y.abs() * 1.6) {
        g.gesture.cancel();
        g.motion = Motion::Address;
        (g.pointer.aims, g.pointer.last) = (true, g.pointer.from + Vec2::X * gone.x.signum() * slip);
    }
    // Seen from above the target follows the finger, both ways.
    if g.view == 1 && g.stage == Stage::Aim && g.pointer.down && (!clicks || g.pointer.swiped) {
        g.gesture.cancel();
        g.pointer.aims = true;
        if let Some(p) = points.last() {
            let far = g.reach.map_or(100.0, |r| r.total.max(20.0)) as f32;
            acts.write(Act::Far(((g.pointer.last.y - p.y) / height * far * 0.9) as f64));
        }
    }
    if g.pointer.aims {
        if let Some(p) = points.last() {
            let fine = if g.club == Club::Putter { 0.35 } else { 1.0 };
            acts.write(Act::Aim(((p.x - g.pointer.last.x) / height * SWEEP * fine) as f64));
            g.pointer.last = *p;
        }
        if ended {
            g.pointer = default();
        }
        return;
    }
    if clicks && g.pointer.down {
        if ended {
            click = !g.pointer.swiped && !cancelled;
            g.pointer = default();
        }
    } else if let (true, None, Some(spots)) = (g.pointer.down, g.pointer.finger, fast) {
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

    // Controller: a stick is the club.
    let full = reach(g.guide(round.turn));
    // There is a boost where the longest pull is a full swing.
    let whole = full as f64 >= FULL && g.can_boost();
    let stick = match with {
        Scheme::Left => Some(0),
        Scheme::Right => Some(1),
        Scheme::Clicks => None,
    };
    if let Some(path) = stick.map(|i| &pads.paths[i]).filter(|_| !g.pointer.down && k.bar.is_none()) {
        let n = path.len();
        for (i, v) in path.iter().enumerate() {
            let t = now - dt as f64 * (1.0 - (i + 1) as f64 / n as f64);
            match k.stick.feed(t, *v) {
                Pull::Idle => {}
                Pull::At(pull, most) if most > 0.0 => {
                    let (pull, most) = (pull * full, most * full);
                    g.stage = Stage::Swing;
                    g.view = 0;
                    g.motion =
                        if pull > most - 0.08 * full { Motion::Back(pull) } else { Motion::Flick(1.0 - pull / most, most) };
                }
                Pull::At(..) => {}
                Pull::Off => {
                    g.motion = Motion::Address;
                    g.go(Stage::Aim);
                }
                Pull::Hit(s) => {
                    let boost = k.taps as f64 / TAPS as f64;
                    k.ready = false;
                    g.load = 0.0;
                    g.commit(Strike { power: s.power * full as f64, boost, ..s }, None, style);
                    return;
                }
            }
        }
        if k.stick.on() {
            k.ready = false;
            if hands.button(Do::Boost) && whole && k.taps < TAPS {
                k.taps += 1;
                moments.write(Moment::Boost);
            }
            g.load = k.taps as f64 / TAPS as f64;
            return;
        }
        (k.taps, g.load) = (0, 0.0);
    }

    // One button of the keyboard or a controller, or a click where the player wants it.
    let by_pad = with != Scheme::Left;
    let hold = keys.any_pressed([KeyCode::Space, KeyCode::Enter]) || by_pad && pads.pressed(GamepadButton::South);
    let push = hands.key(Do::Swing) || by_pad && pad(GamepadButton::South) || click;
    if push && k.bar.is_none() && !g.gesture.active() {
        k.bar = Some(Bar::Load(0.0, 0.0, hold));
        g.view = 0;
    } else if let Some(bar) = k.bar {
        let top = 1.0 + if whole { RED } else { 0.0 };
        k.bar = match bar {
            Bar::Load(_, t, held) => {
                let t = t + dt;
                // Up, and back down for whoever waits too long.
                let u = LOAD * t;
                let u = if u > top { 2.0 * top - u } else { u };
                if u <= 0.0 {
                    None
                } else if push || held && !hold && t > LONG {
                    let boost = (u > 1.0) as u8 as f32;
                    if boost > 0.0 {
                        moments.write(Moment::Boost);
                    }
                    Some(Bar::Fall(0.0, u.min(1.0) * full, boost))
                } else {
                    Some(Bar::Load(u, t, held && hold))
                }
            }
            Bar::Fall(t, p, boost) => {
                let t = t + dt;
                if push || t > FALL + 0.3 {
                    (k.bar, g.bar, g.load) = (None, None, 0.0);
                    let strike = timed_strike(p as f64, (t - FALL) as f64);
                    g.commit(Strike { boost: boost as f64, ..strike }, None, style);
                    return;
                }
                Some(Bar::Fall(t, p, boost))
            }
        };
    }
    match k.bar {
        Some(Bar::Load(u, ..)) => {
            (g.motion, g.stage) = (Motion::Back(u.min(1.0) * full), Stage::Swing);
            (g.bar, g.load) = (Some((u * full, false)), (u > 1.0) as u8 as f64);
            return;
        }
        Some(Bar::Fall(t, p, boost)) => {
            g.motion = Motion::Flick((t / FALL * 0.9).min(0.92), p);
            (g.bar, g.load) = (Some((p * (1.0 - t / FALL), true)), boost as f64);
            return;
        }
        None if g.bar.take().is_some() => {
            g.motion = Motion::Address;
            g.go(Stage::Aim);
        }
        None => {}
    }

    // Until then a hand at the bottom has not moved. The thread of the mouse is a little behind.
    let mut resting = now - 0.004;
    if let Some(mut f) = fake
        && !f.samples.is_empty()
    {
        if f.clock.is_none() {
            g.gesture.begin(f.samples[0]);
        }
        let t = f.clock.unwrap_or(0.0) + dt as f64;
        (f.clock, resting) = (Some(t), t);
        samples = f.samples.extract_if(.., |s| s.t <= t).collect();
    }

    let (mut hit, was) = (None, g.gesture.heat());
    for s in samples {
        if let Some(strike) = g.gesture.feed(s) {
            hit = Some(strike);
            break;
        }
    }
    if hit.is_none() {
        g.gesture.rest(resting);
    }
    if was < 1.0 && g.gesture.heat() >= 1.0 && g.can_boost() {
        moments.write(Moment::Boost);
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
            g.view = 0;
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
    /// `line` is degrees off straight, `tempo` how fast (above 0) or slow, `hold` seconds at the bottom.
    pub fn swing(power: f64, line: f64, tempo: f64, hold: f64) -> Self {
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
            samples.push(Sample { t: down + hold + flick * k, x: power * k * line.to_radians().tan(), y: power * (1.0 - k) });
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
            super::Moment::Boost => (0.3, 0.8, 90),
            super::Moment::Twist => (0.35, 0.0, 70),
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
