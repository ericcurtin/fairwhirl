// SPDX-License-Identifier: Apache-2.0
//! Somebody with a controller, for scripts and tests. It looks at the screen and at the state of
//! the game, but all it ever does is to press buttons and to move sticks.
//!
//! ```text
//! pad plug | pad unplug | pad south | pad hold south 0.8 | pad left | pad l | pad start
//! pad stick 0 -1 0.5 | pad lstick 1 0 0.3
//! pad to Settings | pad go Play golf | pad type Sam | pad play | pad play off
//! ```

use crate::{
    app::{Book, Hud, Profile, Round, Scheme, Screen, Stage},
    play::Game,
    ui::{
        Tap,
        focus::{self, Board, Focus, Item},
    },
};
use bevy::{
    input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
    },
    prelude::*,
};
use fairwhirl_core::{Club, swing::FULL};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Debug)]
enum Do {
    Wait(f32),
    Button(GamepadButton, bool),
    /// The right one or the left one, where to, seconds.
    Stick(bool, Vec2, f32),
    Plug(bool),
}

#[derive(Clone, Debug)]
enum Goal {
    /// Words on a button, and whether to press it.
    Words(String, bool),
    Letter(char),
}

#[derive(Resource, Default)]
pub struct Pilot {
    pad: Option<Entity>,
    todo: VecDeque<Do>,
    goals: VecDeque<Goal>,
    /// Seconds of the present thing, and where the sticks are.
    clock: f32,
    at: [Vec2; 2],
    from: Vec2,
    steps: u32,
    auto: Option<Auto>,
}

#[derive(Default)]
struct Auto {
    stage: Option<Stage>,
    time: f32,
    did: u8,
    shots: u32,
}

/// The names of the buttons in a script.
fn button(name: &str) -> Option<GamepadButton> {
    use GamepadButton::*;
    Some(match name {
        "south" => South,
        "east" => East,
        "west" => West,
        "north" => North,
        "up" => DPadUp,
        "down" => DPadDown,
        "left" => DPadLeft,
        "right" => DPadRight,
        "l" => LeftTrigger,
        "r" => RightTrigger,
        "start" => Start,
        "select" => Select,
        _ => return None,
    })
}

impl Pilot {
    pub fn busy(&self) -> bool {
        !self.todo.is_empty() || !self.goals.is_empty()
    }

    fn press(&mut self, b: GamepadButton, long: f32) {
        self.todo.extend([Do::Button(b, true), Do::Wait(long), Do::Button(b, false), Do::Wait(0.08)]);
    }

    /// A line of a script without its first word.
    pub fn order(&mut self, words: &[&str]) -> bool {
        let num = |i: usize, or: f32| words.get(i).and_then(|w| w.parse().ok()).unwrap_or(or);
        let rest = || words[1..].join(" ");
        match words.first().copied().unwrap_or_default() {
            "plug" => self.todo.push_back(Do::Plug(true)),
            "unplug" => self.todo.push_back(Do::Plug(false)),
            "play" => self.auto = (words.get(1) != Some(&"off")).then(Auto::default),
            "go" => self.goals.push_back(Goal::Words(rest(), true)),
            "to" => self.goals.push_back(Goal::Words(rest(), false)),
            "type" => self.goals.extend(rest().chars().map(Goal::Letter)),
            "stick" | "lstick" => {
                let right = words[0] == "stick";
                if self.todo.is_empty() {
                    // From where it is, not from the middle.
                    self.from = self.at[right as usize];
                }
                self.todo.push_back(Do::Stick(right, Vec2::new(num(1, 0.0), num(2, 0.0)), num(3, 0.0)));
            }
            "hold" => match words.get(1).copied().and_then(button) {
                Some(b) => self.press(b, num(2, 0.5)),
                None => return false,
            },
            w => match button(w) {
                Some(b) => self.press(b, 0.07),
                None => return false,
            },
        }
        true
    }

    /// The hands, one step of time.
    fn act(
        &mut self,
        commands: &mut Commands,
        dt: f32,
        out: &mut MessageWriter<RawGamepadEvent>,
        plugs: &mut MessageWriter<GamepadConnectionEvent>,
    ) {
        let pad = *self.pad.get_or_insert_with(|| commands.spawn(Name::new("script")).id());
        self.clock += dt;
        while let Some(d) = self.todo.front().cloned() {
            let took = match d {
                Do::Wait(s) if self.clock < s => return,
                Do::Wait(s) => s,
                Do::Button(button, on) => {
                    out.write(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, button, on as u8 as f32)));
                    0.0
                }
                Do::Plug(on) => {
                    let how = if on {
                        GamepadConnection::Connected { name: "script".into(), vendor_id: None, product_id: None }
                    } else {
                        GamepadConnection::Disconnected
                    };
                    plugs.write(GamepadConnectionEvent::new(pad, how));
                    0.0
                }
                Do::Stick(right, to, s) => {
                    let k = if s > 0.0 { (self.clock / s).min(1.0) } else { 1.0 };
                    let now = self.from.lerp(to, k);
                    if self.at[right as usize] != now {
                        self.at[right as usize] = now;
                        let axes = if right {
                            [GamepadAxis::RightStickX, GamepadAxis::RightStickY]
                        } else {
                            [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY]
                        };
                        for (axis, v) in axes.into_iter().zip(now.to_array()) {
                            out.write(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(pad, axis, v)));
                        }
                    }
                    if k < 1.0 {
                        return;
                    }
                    s
                }
            };
            self.clock -= took;
            self.todo.pop_front();
            if let Some(Do::Stick(right, ..)) = self.todo.front() {
                self.from = self.at[*right as usize];
            }
        }
        self.clock = 0.0;
    }
}

/// The way from one button to another, as presses. `None` if there is none.
pub fn route(items: &[Item], from: Entity, goal: impl Fn(&Item) -> bool) -> Option<Vec<GamepadButton>> {
    use GamepadButton::*;
    let mut seen = HashSet::from([from]);
    let mut todo = VecDeque::from([(from, Vec::new())]);
    while let Some((e, way)) = todo.pop_front() {
        let Some(x) = items.iter().find(|x| x.e == e) else { continue };
        if goal(x) {
            return Some(way);
        }
        for (b, d) in [(DPadUp, Vec2::NEG_Y), (DPadDown, Vec2::Y), (DPadLeft, Vec2::NEG_X), (DPadRight, Vec2::X)] {
            if d.x != 0.0 && x.dial() {
                continue;
            }
            if let Some(n) = focus::next(items, x.area, x.list, Some(e), d)
                && seen.insert(n.e)
            {
                let mut way = way.clone();
                way.push(b);
                todo.push_back((n.e, way));
            }
        }
    }
    None
}

fn words(e: Entity, texts: &Query<&Text>, kids: &Query<&Children>) -> String {
    let (mut out, mut todo) = (Vec::new(), vec![e]);
    while let Some(e) = todo.pop() {
        out.extend(texts.get(e).ok().map(|t| t.0.clone()));
        todo.extend(kids.get(e).iter().flat_map(|c| c.iter().rev()));
    }
    out.join(" ")
}

pub fn fly(
    mut commands: Commands,
    mut p: ResMut<Pilot>,
    time: Res<Time>,
    (mut out, mut plugs): (MessageWriter<RawGamepadEvent>, MessageWriter<GamepadConnectionEvent>),
    (focus, hud, screen): (Res<Focus>, Res<Hud>, Res<State<Screen>>),
    (game, round, me, book): (Option<Res<Game>>, Option<Res<Round>>, Res<Profile>, Res<Book>),
    board: Board,
    (texts, kids): (Query<&Text>, Query<&Children>),
) {
    let p = &mut *p;
    if p.todo.is_empty()
        && let Some(goal) = p.goals.front().cloned()
    {
        // One step at a time, because the page may change on the way.
        let items = board.items();
        // A golfer may stand there without the name.
        let words = |x: &Item| match x.tap {
            Tap::Golfer(i) | Tap::Favourite(i) => book.golfers[i].name.clone(),
            _ => words(x.e, &texts, &kids),
        };
        let find = |x: &Item| match &goal {
            Goal::Letter(c) => {
                x.tap == Tap::Letter(*c)
                    || x.tap == Tap::Letter(c.to_ascii_lowercase())
                    || x.tap == Tap::Letter(c.to_ascii_uppercase())
            }
            Goal::Words(w, _) => words(x) == *w,
        };
        let part = |x: &Item| matches!(&goal, Goal::Words(w, _) if words(x).contains(w.as_str()));
        let any = items.iter().any(find);
        let is = |x: &Item| if any { find(x) } else { part(x) };
        let way = focus.button.and_then(|b| route(&items, b, is));
        p.steps += 1;
        match way {
            Some(w) if w.is_empty() => {
                if !matches!(goal, Goal::Words(_, false)) {
                    p.press(GamepadButton::South, 0.07);
                }
                p.todo.push_back(Do::Wait(0.15));
                p.goals.pop_front();
                p.steps = 0;
            }
            Some(w) => p.press(w[0], 0.05),
            // Reading, or nothing chosen yet.
            None if p.steps < 40 => p.press(if p.steps < 30 { GamepadButton::DPadDown } else { GamepadButton::DPadUp }, 0.05),
            None => {
                let all: Vec<_> = items.iter().map(words).collect();
                warn!("no way to {goal:?} from {:?}, only {all:?}", focus.tap);
                p.goals.pop_front();
                p.steps = 0;
            }
        }
        if p.steps > 200 {
            warn!("lost on the way to {goal:?} at {:?}", focus.tap);
            p.goals.pop_front();
            p.steps = 0;
        }
    }
    if p.todo.is_empty()
        && *screen.get() == Screen::Play
        && !hud.paused
        && let Some(mut a) = p.auto.take()
    {
        if let (Some(g), Some(r)) = (game, round) {
            swing(p, &mut a, &g, &r, me.settings.with, time.delta_secs());
        }
        p.auto = Some(a);
    }
    p.act(&mut commands, time.delta_secs(), &mut out, &mut plugs);
}

/// Plays one hole after the other, the way the player likes to swing. Now and then with a boost, and with spin in
/// the air.
fn swing(p: &mut Pilot, a: &mut Auto, g: &Game, r: &Round, with: Scheme, dt: f32) {
    use GamepadButton::*;
    if a.stage != Some(g.stage) {
        *a = Auto { stage: Some(g.stage), shots: a.shots, ..default() };
    }
    a.time += dt;
    let turned = g.club != Club::Putter && a.shots % 5 == 2;
    match g.stage {
        Stage::Flight if turned && a.did == 0 && a.time > 0.6 => {
            // Towards the flag, if it would miss it.
            let ahead = glam::DVec2::new(g.heading.sin(), -g.heading.cos());
            let end = g.live.as_ref().map_or(g.map.pin, |l| glam::DVec2::new(l.end.x, l.end.z));
            let side = (g.map.pin - end).dot(glam::DVec2::new(-ahead.y, ahead.x)).signum() as f32;
            p.todo.push_back(Do::Stick(false, Vec2::X * side, 0.05));
            p.press(South, 0.07);
            p.todo.push_back(Do::Stick(false, Vec2::ZERO, 0.05));
            (a.did, a.time) = (1, 0.0);
        }
        Stage::Flyover | Stage::Flight | Stage::Rest | Stage::Replay if a.time > 0.8 => {
            p.press(South, 0.07);
            a.time = 0.0;
        }
        Stage::HoleOver if a.time > 2.5 => {
            p.press(South, 0.07);
            a.time = 0.0;
        }
        Stage::Aim if a.did == 0 && a.time > 0.6 => {
            p.press(North, 0.07);
            (a.did, a.time) = (1, 0.0);
        }
        Stage::Aim if a.did == 1 && a.time > 0.8 && g.thinking.is_none() => {
            let guide = g.guide(r.turn);
            let full = crate::play::input::reach(guide);
            let share = guide as f32 / full;
            let play = g.play(r.turn);
            info!("shot {} {:?} from {:?}, {:.0} m left, power {guide:.2}", play.strokes + 1, g.club, play.lie, play.to_pin());
            a.shots += 1;
            let boost = guide >= FULL && g.club != Club::Putter && a.shots % 3 == 1;
            if with == Scheme::Clicks || with == Scheme::Right && a.shots.is_multiple_of(4) {
                use crate::play::input::{FALL, LOAD};
                let press = |p: &mut Pilot| p.todo.extend([Do::Button(South, true), Do::Wait(0.05), Do::Button(South, false)]);
                press(p);
                p.todo.push_back(Do::Wait((if boost { 1.05 } else { share } / LOAD - 0.05).max(0.0)));
                press(p);
                p.todo.push_back(Do::Wait(FALL - 0.05));
                press(p);
            } else {
                let deep = -crate::play::stick::pull(share);
                let to = |x: f32, y: f32, s: f32| Do::Stick(with == Scheme::Right, Vec2::new(x, y), s);
                p.todo.extend([to(0.0, deep, 0.45), Do::Wait(0.05)]);
                if boost {
                    (0..3).for_each(|_| p.press(South, 0.05));
                }
                p.todo.extend([Do::Wait(0.15), to(0.0, 0.9, 0.09), Do::Wait(0.05), to(0.0, 0.0, 0.05)]);
            }
            (a.did, a.time) = (2, 0.0);
        }
        // It did not count.
        Stage::Aim if a.did == 2 && a.time > 6.0 => (a.did, a.time) = (0, 0.0),
        _ => {}
    }
}
