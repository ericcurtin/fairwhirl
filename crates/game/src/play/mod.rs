// SPDX-License-Identifier: Apache-2.0
//! The round: whose turn it is, the swing, the ball and what follows.

pub mod input;
pub mod lesson;
pub mod pointer;
mod steps;

use crate::{
    app::{Act, Book, HoleEnd, Hud, LastShot, Mode, Monitor, Plan, Profile, Round, Screen, SensorKind, Stage, Toast, ToastKind},
    world::Order,
};
use bevy::{prelude::*, tasks::Task};
use fairwhirl_content::{
    HoleMap,
    bot::{self, Bag},
    golfers::SwingStyle,
};
use fairwhirl_core::{
    Air, BallEvent, Club, Launch, Phase, Rng, Sim, Surface,
    progress::{Fact, Gain, Stamp},
    round::{HolePlay, Outcome},
    swing::{Contact, Gesture, Intent, Skill, Strike},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;

/// What the golfer's body is doing. The people module turns it into a pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Motion {
    /// Standing beside the ball, between shots.
    #[default]
    Wait,
    Address,
    /// Club going back, 0 to 1.1.
    Back(f32),
    /// Share of the way down while the player flicks, and the power.
    Flick(f32, f32),
    /// The strike is decided. Seconds until the club meets the ball, and the power.
    Down(f32, f32),
    /// Seconds since the strike, and the power.
    Through(f32, f32),
    /// Seconds since the feeling began.
    Feel(Feeling, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feeling {
    Thrilled,
    Pleased,
    Calm,
    Cross,
    Furious,
}

/// Things that happen in play. Sound, effects, crowd and camera listen.
#[derive(Message, Clone, Copy, Debug)]
pub enum Moment {
    Strike {
        club: Club,
        contact: Contact,
        lie: Surface,
        speed: f32,
        at: Vec3,
    },
    Ball {
        event: BallEvent,
        at: Vec3,
    },
    Rest {
        outcome: Outcome,
        left: f32,
        feeling: Feeling,
    },
    HoleOver {
        to_par: i32,
    },
    /// A new shot is being set up.
    Setup,
}

/// A ball in motion.
#[derive(Clone)]
pub struct Live {
    pub sim: Sim,
    pub club: Club,
    pub launch: Launch,
    pub contact: Contact,
    pub heading: f64,
    pub from: Surface,
    pub power: f64,
    /// Points for the tracer.
    pub path: Vec<Vec3>,
    /// Seconds at each point.
    pub times: Vec<f32>,
    /// Where and when it will stop, and when it first lands.
    pub end: DVec3,
    pub end_time: f64,
    pub land_time: f64,
    pub land: DVec3,
    pub ends_in: Phase,
    pub measured: Option<([bool; 4], Option<f64>)>,
    pub before: DVec3,
    spare: f64,
    /// Seconds the ball waits on the club face.
    pub freeze: f32,
}

impl Live {
    pub fn pos(&self) -> Vec3 {
        // Between two fixed steps.
        let p = self.sim.ball.pos + self.sim.ball.vel * if self.sim.ball.phase.done() { 0.0 } else { self.spare };
        p.as_vec3()
    }
}

/// A shot kept for replays.
#[derive(Clone)]
pub struct Tape {
    pub live: Live,
    pub golfer: String,
}

#[derive(Resource)]
pub struct Game {
    pub map: Arc<HoleMap>,
    pub plays: Vec<HolePlay>,
    bags: Vec<Bag>,
    pub air: Air,
    pub stage: Stage,
    /// Seconds in this stage.
    pub clock: f32,
    pub heading: f64,
    pub club: Club,
    pub intent: Intent,
    pub advice: Option<bot::Plan>,
    thinking: Option<Task<bot::Plan>>,
    pub gesture: Gesture,
    pending: Option<(Strike, Option<Reading>)>,
    pub motion: Motion,
    pub live: Option<Live>,
    pub tape: Option<Tape>,
    pub best_tape: Option<Tape>,
    pub feeling: Feeling,
    pub over: Option<HoleEnd>,
    rng: Rng,
    /// Look from above or from the green.
    pub view: u8,
    pub grid: bool,
    pub pointer: input::Pointer,
    speech_left: f32,
    /// Predicted run of the chosen club, for the landing mark.
    pub reach: Option<Reach>,
    reach_key: Option<(Club, i64, i64, i64)>,
    mulligan: Option<HolePlay>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub carry: f64,
    pub total: f64,
    pub land: DVec3,
    pub end: DVec3,
}

/// A shot measured by a launch monitor.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub launch: Launch,
    pub club_speed: Option<f64>,
    /// Launch, spin, axis, club speed.
    pub guessed: [bool; 4],
}

impl Game {
    pub fn play(&self, turn: usize) -> &HolePlay {
        &self.plays[turn.min(self.plays.len() - 1)]
    }
    pub fn bag(&self, turn: usize) -> &Bag {
        &self.bags[turn.min(self.bags.len() - 1)]
    }
    pub fn go(&mut self, s: Stage) {
        self.stage = s;
        self.clock = 0.0;
    }
    pub fn aim_dir(&self) -> Vec3 {
        Vec3::new(self.heading.sin() as f32, 0.0, -self.heading.cos() as f32)
    }
    /// Where the ball is drawn.
    pub fn ball(&self, turn: usize) -> Vec3 {
        match &self.live {
            Some(l) => l.pos(),
            None => self.play(turn).ball.as_vec3(),
        }
    }
}

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Moment>()
            .add_message::<Act>()
            .add_message::<Toast>()
            .init_resource::<Hud>()
            .init_resource::<Monitor>()
            .init_resource::<input::Keys>()
            .init_resource::<lesson::Lesson>()
            .add_systems(Startup, pointer::start)
            .add_systems(OnEnter(Screen::Play), steps::begin)
            .add_systems(OnExit(Screen::Play), steps::leave)
            .add_systems(
                Update,
                (
                    steps::open_hole,
                    input::read,
                    steps::acts,
                    lesson::teach,
                    steps::think,
                    steps::advance,
                    steps::fly,
                    steps::report,
                )
                    .chain()
                    .run_if(in_state(Screen::Play)),
            );
    }
}

/// How long the body needs from the decision to the ball.
pub fn delay(style: SwingStyle, club: Club, power: f64) -> f32 {
    match (style, club) {
        (_, Club::Putter) => 0.14,
        (SwingStyle::SlapShot, c) if (c.is_wood() || c == Club::Hybrid4) && power > 0.55 => 0.78,
        _ => 0.09,
    }
}

/// Adds progress facts and turns what was earned into notices.
pub struct Ledger<'a> {
    pub profile: &'a mut Profile,
    pub book: &'a Book,
    pub round: u64,
}

impl Ledger<'_> {
    pub fn add(&mut self, fact: &Fact, toasts: &mut MessageWriter<Toast>) -> Gain {
        let day = crate::app::today();
        let n = self.profile.progress.next_fact(self.round);
        let gain = self.profile.progress.apply(Stamp { round: self.round, n, day }, fact, &self.book.awards);
        announce(&gain, self.book, toasts);
        gain
    }
}

fn announce(g: &Gain, book: &Book, toasts: &mut MessageWriter<Toast>) {
    let mut say = |kind, title: String, text: String| {
        toasts.write(Toast { kind, title, text });
    };
    if let Some(l) = g.level_up {
        say(ToastKind::Level, format!("Level {l}"), "You reached a new level.".into());
    }
    for u in &g.unlocks {
        if let Some(a) = book.awards.iter().find(|a| a.id == u.id) {
            let tier = ["Bronze", "Silver", "Gold", "Platinum"].get(u.tier.max(1) as usize - 1).unwrap_or(&"Platinum");
            say(ToastKind::Award, a.name.clone(), if a.tiers.len() > 1 { (*tier).into() } else { a.text.replace("{}", "1") });
        }
    }
    for (i, closed) in g.ring_closed.iter().enumerate() {
        if *closed {
            let name = ["Swings", "Good strikes", "Active minutes"][i];
            say(ToastKind::Ring, format!("{name} ring closed"), "Daily goal reached.".into());
        }
    }
    if let Some(c) = &g.challenge {
        say(ToastKind::Challenge, "Weekly challenge done".into(), c.text());
    }
    if let Some(r) = g.record {
        say(ToastKind::Record, "New record".into(), r.into());
    }
}

/// Wind for a hole: the usual one, a little different each round.
pub fn wind_for(course: usize, hole: usize, seed: u64) -> Vec2 {
    let (speed, to) = fairwhirl_content::courses()[course].holes[hole].wind;
    let mut r = Rng::new(seed ^ 0x57D).fork(hole as u64);
    let a = (to + r.range(-35.0, 35.0)).to_radians();
    let s = (speed * r.range(0.4, 1.5)).min(9.0);
    Vec2::new((a.sin() * s) as f32, (-a.cos() * s) as f32)
}

/// How high the ball sits on its peg.
pub fn tee_lift(c: Club) -> f64 {
    steps::tee_height(c)
}

/// Clubs drawn, one file per kind.
pub fn club_model(c: Club, putter: &str) -> String {
    match c {
        Club::Driver => "club_driver".into(),
        Club::Wood3 | Club::Wood5 => "club_wood".into(),
        Club::Hybrid4 => "club_hybrid".into(),
        Club::Putter => putter.into(),
        c if c.is_wedge() => "club_wedge".into(),
        _ => "club_iron".into(),
    }
}
