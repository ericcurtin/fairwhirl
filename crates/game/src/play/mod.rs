// SPDX-License-Identifier: Apache-2.0
//! The round: whose turn it is, the swing, the ball and what follows.

pub mod binds;
pub mod contest;
pub mod cup;
pub mod friends;
pub mod input;
pub mod kept;
pub mod lesson;
pub mod pointer;
pub mod put;
pub mod rival;
pub mod sink;
pub mod steps;
pub use input::NUDGED;
pub use steps::PREVIEW;
pub mod stick;

use crate::{
    app::{
        Act, Book, HoleEnd, Hud, LastShot, Mode, Monitor, Plan, Player, Profile, Round, Screen, SensorKind, Stage, Toast,
        ToastKind,
    },
    world::Order,
};
use bevy::{prelude::*, tasks::Task};
use fairwhirl_content::{
    HoleMap,
    bot::{self, Bag},
    golfers::SwingStyle,
};
use fairwhirl_core::{
    Air, BallEvent, Club, Ground, Launch, Measured, Rng, Sim, Surface,
    bests::{Kind, Size, What},
    flight::Turf,
    ground::Lies,
    house::{Spot, Turns},
    progress::{Fact, Filed, Gain, Stamp},
    range::Target,
    round::{HolePlay, Outcome},
    swing::{Contact, Gesture, Intent, ShotKind, Strike},
    tips::{Coach, Tip},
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
    /// A personal best: the golfer's own celebration.
    Record,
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
    /// The ball is taken away from a wall.
    Freed,
    HoleOver {
        to_par: i32,
    },
    /// A personal best fell.
    Cheer(Size),
    /// A new shot is being set up.
    Setup,
    /// A full pull was held until the boost was there.
    Boost,
    /// The player has begun to turn the ball in the air.
    Twist,
}

/// The player turns the ball in the air, seconds before the end of this frame: right and forward.
#[derive(Clone, Copy, Debug)]
pub struct Push {
    pub ago: f64,
    pub way: DVec2,
}

/// Where and when a ball will land and stop.
#[derive(Clone, Debug)]
pub struct Ahead {
    pub end: DVec3,
    pub end_time: f64,
    pub land_time: f64,
    pub land: DVec3,
    /// From when until when there is something to see: the landing, sand, water or the flag close by. Else it only rolls.
    pub busy: Vec<(f64, f64)>,
    /// All of its way, and when it is where.
    pub way: Vec<Vec3>,
    pub when: Vec<f32>,
}

/// Seconds after the landing that are always seen as they are, and metres to the flag and to water.
const FRESH: f64 = 2.0;
const NEAR_PIN: f64 = 25.0;
const NEAR_WATER: f64 = 8.0;
/// How much faster a ball that only rolls out is shown, at most, and the metres at the end that are not.
const HASTE: f32 = 3.0;
const LAST: f32 = 1.0;

/// Whether something can still happen to a ball at `p`.
fn eventful(map: &HoleMap, p: DVec3) -> bool {
    let wet = |far: f64| {
        (0..8).any(|i| {
            let q = p.xz() + DVec2::from_angle(i as f64 * std::f64::consts::FRAC_PI_4) * far;
            map.water(q.x, q.y).is_some()
        })
    };
    p.xz().distance(map.pin) < NEAR_PIN || map.surface(p.x, p.z) == Surface::Sand || wet(NEAR_WATER) || wet(NEAR_WATER * 0.5)
}

impl Ahead {
    fn of(mut sim: Sim, map: &HoleMap) -> Self {
        let (mut land_time, mut busy, mut look) = (None, vec![], 0.0);
        let (mut way, mut when) = (vec![sim.ball.pos.as_vec3()], vec![sim.time as f32]);
        while !sim.ball.phase.done() {
            sim.step(map, &mut |_| {});
            let p = sim.ball.pos.as_vec3();
            if p.distance(way[way.len() - 1]) > 0.05 || sim.ball.phase.done() {
                way.push(p);
                when.push(sim.time as f32);
            }
            if sim.landed.is_some() && land_time.is_none() {
                land_time = Some(sim.time);
                busy = vec![(sim.time, sim.time + FRESH)];
            }
            if land_time.is_some() && sim.time >= look {
                look = sim.time + 0.1;
                if eventful(map, sim.ball.pos) {
                    let until = sim.time + 0.3;
                    match busy.last_mut().filter(|q| q.1 >= sim.time) {
                        Some(q) => q.1 = q.1.max(until),
                        None => busy.push((sim.time, until)),
                    }
                }
            }
        }
        Self {
            way,
            when,
            end: sim.ball.pos,
            end_time: sim.time,
            land_time: land_time.unwrap_or(sim.time),
            land: sim.landed.unwrap_or(sim.ball.pos),
            busy: if land_time.is_some() { busy } else { vec![(0.0, sim.time)] },
        }
    }
}

/// A ball in motion.
#[derive(Clone)]
pub struct Live {
    pub sim: Sim,
    pub club: Club,
    pub launch: Launch,
    pub contact: Contact,
    /// The word for it, which medals and XP go by.
    pub said: Contact,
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
    pub busy: Vec<(f64, f64)>,
    /// The whole way as it was worked out when the ball left, and when it is where.
    pub way: Vec<Vec3>,
    pub when: Vec<f32>,
    pub measured: Option<Reading>,
    pub before: DVec3,
    /// How the player has turned it in the air so far.
    pub twist: DVec2,
    spare: f64,
    /// Seconds the ball waits on the club face.
    pub freeze: f32,
    /// A shot of the rival: the middle of its flight is left out, and it rolls out sooner.
    pub brief: bool,
    /// The game has made it better than it was measured.
    pub helped: bool,
}

impl Live {
    /// How fast its time runs on screen: a ball that only rolls out does so faster, but for the last metre. It stops at
    /// the same place. Real balls and putts always take their time.
    pub fn pace(&self) -> f32 {
        if self.club == Club::Putter || self.measured.is_some() {
            return 1.0;
        }
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        let left = self.sim.ball.pos.xz().distance(self.end.xz()) as f32;
        let t = self.sim.time;
        if self.brief {
            return 1.0 + 3.0 * ease((t - self.land_time - 0.5) as f32 / 0.5) * ease((left - LAST) / 1.4);
        }
        // In the air everything counts, and later it slows down before there is something to see.
        let free = if t < self.land_time { 0.0 } else { self.busy.iter().map(|q| (q.0 - t).max(t - q.1)).fold(9.0, f64::min) };
        1.0 + (HASTE - 1.0) * ease(free as f32 / 0.9) * ease((left - LAST) / 1.4)
    }

    /// A ball that sets off, with the end of its way worked out.
    pub fn new(sim: Sim, map: &HoleMap) -> Self {
        let Ahead { end, end_time, land_time, land, busy, way, when } = Ahead::of(sim.clone(), map);
        Self {
            way,
            when,
            path: vec![sim.ball.pos.as_vec3()],
            times: vec![0.0],
            end,
            end_time,
            land_time,
            land,
            busy,
            twist: DVec2::ZERO,
            before: sim.ball.pos,
            sim,
            club: Club::Driver,
            launch: Launch::default(),
            contact: Contact::default(),
            said: Contact::default(),
            heading: 0.0,
            from: Surface::Tee,
            power: 1.0,
            measured: None,
            spare: 0.0,
            brief: false,
            helped: false,
            freeze: 0.0,
        }
    }

    /// Seconds on its way, between two fixed steps too.
    pub fn time(&self) -> f32 {
        (self.sim.time + if self.sim.ball.phase.done() { 0.0 } else { self.spare }) as f32
    }

    /// Lets time go on as the game does.
    #[cfg(test)]
    pub fn go_on(&mut self, map: &HoleMap, dt: f32) {
        self.spare += (dt * self.pace()) as f64;
        while self.spare >= fairwhirl_core::flight::STEP && !self.sim.ball.phase.done() {
            self.spare -= fairwhirl_core::flight::STEP;
            self.sim.step(map, &mut |_| {});
        }
    }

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
}

#[derive(Resource)]
pub struct Game {
    pub map: Arc<HoleMap>,
    pub plays: Vec<HolePlay>,
    /// What finishing the hole earned each player, once it is in their book.
    pub booked: Vec<Option<Gain>>,
    bags: Vec<Bag>,
    pub air: Air,
    pub turf: Turf,
    pub lies: Lies,
    pub stage: Stage,
    /// Seconds in this stage.
    pub clock: f32,
    pub heading: f64,
    pub club: Club,
    pub intent: Intent,
    pub kind: ShotKind,
    /// How far the player has moved the target, metres.
    pub far: f64,
    /// The pull for a kind of shot that is no full swing, and what it was worked out for.
    eased: Option<((Club, i64, i64, i64), f64)>,
    /// The way of the putt as it would roll, and for how long it has been shown.
    pub preview: Option<(Vec<Vec3>, f32)>,
    pub advice: Option<bot::Plan>,
    /// About the shot before.
    pub tip: Option<Arc<Tip>>,
    /// Advice, and the clubs again if the player hits further or shorter than was thought.
    pub thinking: Option<Task<(bot::Plan, Option<Bag>)>>,
    pub gesture: Gesture,
    pending: Option<(Strike, Option<Reading>)>,
    pub motion: Motion,
    pub live: Option<Live>,
    pub tape: Option<Tape>,
    pub feeling: Feeling,
    /// Which of several ways to show it.
    pub way: u32,
    /// Whose shot that was about.
    pub whose: usize,
    /// The celebration that runs, if one does.
    pub cheer: Option<Size>,
    /// Off after a mulligan on this hole, for each player.
    pub clean: Vec<bool>,
    /// The longest drive here before the shot that is on its way.
    pub line: Option<f64>,
    pub over: Option<HoleEnd>,
    rng: Rng,
    /// What the rival thinks of, and the shot he hits now, worked out before.
    pub rival: rival::Mind,
    fixed: Option<(Launch, Contact)>,
    /// Nobody wants to see all of it.
    hurry: bool,
    /// Who plays next, and in which order they start the hole.
    turns: Turns,
    rank: Vec<usize>,
    /// Seconds that this shot has taken, and whether that was too long.
    pub taken: f32,
    late: bool,
    /// So many putts whoever counts them will say.
    pub count: u32,
    /// Look from above or from the green.
    pub view: u8,
    /// The flight over the hole was asked for, and leads back to the ball.
    again: bool,
    /// Who plays after the ball in the air, and from what lie with what club. None inside: the hole is over.
    pub after: Option<Option<(usize, Surface, Club)>>,
    /// On the range club and line stay as they were for the ball before.
    kept: bool,
    /// The range with another flag to play to, being made beside the game.
    pub turning: Option<Task<Arc<HoleMap>>>,
    /// What is played at there, and what will be once that is ready.
    pub target: Target,
    next: Option<Target>,
    /// Where the flag stands if nobody moves it.
    home: DVec2,
    pub grid: bool,
    pub pointer: input::Pointer,
    /// The bar of a swing with a button, and whether it empties. The boost loaded without a drag, 0 to 1.
    pub bar: Option<(f32, bool)>,
    pub load: f64,
    /// Seconds for which the meter still shows how to swing with a stick.
    pub nudge: f32,
    pushes: Vec<Push>,
    /// The rest of the flight after the player has turned the ball.
    ahead: Option<Task<Ahead>>,
    /// It has turned again since.
    stale: bool,
    /// What a game on the range keeps in mind.
    pub bout: contest::Bout,
    /// The last swing on screen.
    pub last: Option<Strike>,
    speech_left: f32,
    /// Predicted run of the chosen club, for the landing mark.
    pub reach: Option<Reach>,
    reach_key: Option<(Club, i64, i64, i64)>,
    reaching: Option<Task<Reach>>,
    undo: Option<Undo>,
    /// The club picked by hand for this shot. Without one the club is a suggestion.
    pub chosen: Option<Club>,
    /// The club of the ball before, on the range.
    pub same: Option<Club>,
    /// What the last measured shot was hit with, as far as anybody knows.
    pub guess: Option<Guess>,
}

/// The club of a measured shot. A monitor sees the ball, not the club, so this is a guess
/// until the player says so. The shot itself never depends on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guess {
    pub turn: usize,
    pub club: Club,
    /// The player said so.
    pub told: bool,
    /// No other club comes close.
    pub clear: bool,
    /// Ball speed beside a tour player's.
    pub share: f64,
    /// Ball speed as measured, and the player's pace before this shot.
    pub speed: f64,
    pub pace: Option<f64>,
    /// Where it was written down.
    pub filed: Option<Filed>,
}

impl Default for Guess {
    fn default() -> Self {
        Self { turn: 0, club: Club::Iron7, told: false, clear: false, share: 0.8, speed: 0.0, pace: None, filed: None }
    }
}

/// How things stood before the last shot.
#[derive(Clone)]
struct Undo {
    turn: usize,
    play: HolePlay,
    progress: fairwhirl_core::progress::Progress,
    gain: Gain,
    level: (u32, u64, u64),
    coach: Coach,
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
    /// Launch, spin, axis, club speed, direction.
    pub guessed: [bool; 5],
    /// Everything the monitor said.
    pub all: Measured,
}

impl Game {
    /// Only a full swing has a boost.
    /// A finger is on its way to a swing or an aim.
    pub fn held(&self) -> bool {
        self.pointer.down() || self.gesture.active()
    }
    pub fn can_boost(&self) -> bool {
        self.club != Club::Putter && self.kind.with(self.club) == ShotKind::Full
    }
    /// What the body does: a chip is a small swing, however far the ball in the meter goes.
    pub fn body(&self) -> Motion {
        let k = self.kind.with(self.club).top() as f32;
        match self.motion {
            Motion::Back(p) => Motion::Back(p * k),
            Motion::Flick(t, p) => Motion::Flick(t, p * k),
            Motion::Down(t, p) => Motion::Down(t, p * k),
            Motion::Through(t, p) => Motion::Through(t, p * k),
            m => m,
        }
    }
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
    /// Turns the ball in the air. Never a measured one, and no putt.
    pub fn push(&mut self, p: Push) {
        if self.live.as_ref().is_some_and(|l| l.measured.is_none() && l.club != Club::Putter && l.sim.twist > 0.0) {
            self.pushes.push(p);
        }
    }
    pub fn aim_dir(&self) -> Vec3 {
        Vec3::new(self.heading.sin() as f32, 0.0, -self.heading.cos() as f32)
    }
    /// Whose shot is next.
    pub fn up_next(&self) -> Option<usize> {
        self.bout.next.unwrap_or_else(|| self.next_of(&self.plays))
    }
    fn next_of(&self, plays: &[HolePlay]) -> Option<usize> {
        let ball = |p: &HolePlay| Spot { strokes: p.strokes, done: p.finished.is_some(), far: p.to_pin() };
        self.turns.next(&plays.iter().map(ball).collect::<Vec<_>>(), &self.rank)
    }
    /// The club that shot will start with.
    pub fn first_club(&self, turn: usize) -> Club {
        self.club_at(turn, &self.plays[turn])
    }
    fn club_at(&self, turn: usize, p: &HolePlay) -> Club {
        if p.lie == Surface::Green { Club::Putter } else { self.bag(turn).club_for(p.to_pin(), p.lie) }
    }
    /// Who will play once the ball in the air lies still, from where and with what. A real ball that is hit before that
    /// belongs to them.
    fn foresee(&mut self, round: &Round) {
        let (turn, rule) = (round.turn, round.rule_of(round.turn));
        let Some(l) = &self.live else { return };
        let (mut sim, mut plays) = (l.sim.clone(), self.plays.clone());
        sim.finish(&*self.map);
        plays[turn].apply(&sim, l.club, &l.launch, l.heading, &*self.map, rule);
        if round.loose() {
            let (lie, club) = self.next_free(round, &plays[turn]);
            self.after = Some(Some((turn, lie, club)));
            return;
        }
        self.after = Some(self.next_of(&plays).map(|t| (t, plays[t].lie, self.club_at(t, &plays[t]))));
    }
    /// Whether the last shot may be taken again.
    pub fn can_undo(&self, round: &Round) -> bool {
        let allowed = round.plan.mode.free() || round.plan.mode == Mode::Stroke && round.plan.house.again.allows(round.real());
        allowed
            && round.contest.is_none()
            && self.undo.is_some()
            && matches!(self.stage, Stage::Aim | Stage::Rest | Stage::HoleOver)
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
            .init_resource::<kept::Unfinished>()
            .add_systems(Startup, pointer::start)
            .add_systems(Update, steps::give_up);
        round(app);
    }
}

/// The systems that play a round, without a window or a picture.
pub fn round(app: &mut App) {
    app.add_systems(OnEnter(Screen::Play), steps::begin).add_systems(OnExit(Screen::Play), steps::leave).add_systems(
        Update,
        (
            steps::open_hole,
            input::read,
            steps::acts,
            lesson::teach,
            steps::think,
            rival::think,
            steps::advance,
            kept::note_down,
            steps::fly,
            steps::report,
        )
            .chain()
            .run_if(in_state(Screen::Play)),
    );
}

/// Seconds of a run-up, the same with every club and at any power.
pub const SLAP: f32 = 0.78;

/// How long the body needs from the decision to the ball.
pub fn delay(style: SwingStyle, club: Club) -> f32 {
    match (style, club) {
        (_, Club::Putter) => 0.14,
        (SwingStyle::SlapShot, _) => SLAP,
        _ => 0.09,
    }
}

/// Adds progress facts and turns what was earned into notices.
pub struct Ledger<'a> {
    pub profile: &'a mut Profile,
    pub book: &'a Book,
    pub player: &'a mut Player,
    /// Several people play, so notices say who.
    pub group: bool,
}

impl Ledger<'_> {
    pub fn add(&mut self, fact: &Fact, toasts: &mut MessageWriter<Toast>) -> Gain {
        let day = crate::app::today();
        // Never into somebody else's book.
        if self.profile.id != self.player.who {
            return Gain::default();
        }
        let round = self.player.number;
        let n = self.profile.progress.next_fact(round);
        let at = Stamp { round, n, day };
        let gain = self.profile.progress.apply(at, fact, &self.book.awards);
        // After a mulligan the numbers begin again where the shot was.
        self.player.facts.retain(|f| f.0.n < n);
        self.player.facts.push((at, fact.clone()));
        announce(&gain, self.book, self.group.then_some(self.player.name.as_str()), toasts);
        self.player.gain.merge(gain.clone());
        self.player.news |= gain.tells();
        self.player.level = self.profile.progress.level_bar();
        gain
    }
}

fn announce(g: &Gain, book: &Book, who: Option<&str>, toasts: &mut MessageWriter<Toast>) {
    let mut say = |kind, title: String, text: String| {
        let title = who.map_or(title.clone(), |w| format!("{w}: {title}"));
        toasts.write(Toast { kind, title, text });
    };
    if let Some(l) = g.level_up {
        say(ToastKind::Level, format!("Level {l}"), "You reached a new level.".into());
    }
    for u in &g.unlocks {
        if let Some(a) = book.awards.iter().find(|a| a.id == u.id) {
            let tier = ["Bronze", "Silver", "Gold", "Platinum"].get(u.tier.max(1) as usize - 1).unwrap_or(&"Platinum");
            say(
                ToastKind::Award,
                a.name.clone(),
                if a.tiers.len() > 1 { (*tier).into() } else { fairwhirl_content::awards::fill(&a.text, "1") },
            );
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
    // Marks that fell get a celebration instead. A matched score is worth a line.
    for f in g.feats.iter().filter(|f| f.kind == Kind::Matched) {
        let what = match f.what {
            What::HoleScore => format!("{:.0} on hole {}", f.new, f.hole),
            w => format!("{}: {:.0}", w.name(f.hole), f.new),
        };
        say(ToastKind::Record, "Matched your best".into(), what);
    }
}

/// Wind for a hole: the usual one, a little different each round.
pub fn wind_for(course: usize, hole: usize, seed: u64) -> Vec2 {
    let (speed, to) = fairwhirl_content::course::place(course).map_or((0.0, 0.0), |c| c.holes[hole].wind);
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
        Club::Driver => "club_driver_v3".into(),
        Club::Wood3 | Club::Wood5 => "club_wood_v3".into(),
        Club::Hybrid4 => "club_hybrid_v2".into(),
        Club::Putter => putter.into(),
        c if c.is_wedge() => "club_wedge_v2".into(),
        _ => "club_iron_v2".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::Roster;
    use bevy::ecs::system::RunSystemOnce;
    use fairwhirl_core::{
        STEP,
        progress::Metric,
        round::{Card, HoleResult, PuttRule, Putting},
        swing::{Situation, resolve},
    };

    /// A good player on every hole: the ball stops at the same place to the last bit, in less time, and nothing is
    /// hurried near the flag or the water, or at the end.
    #[test]
    fn a_ball_that_only_rolls_out_does_so_faster() {
        let c = &fairwhirl_content::courses()[0];
        let g = fairwhirl_content::golfers().into_iter().find(|g| g.id == "juno").unwrap();
        let bag = Bag::new(g.skill(10));
        let (mut whole, mut shown, mut shots, mut most) = (0.0, 0.0, 0u64, 0.0f64);
        let mut drives = (0.0, 0.0, 0);
        for (i, h) in c.holes.iter().enumerate() {
            let map = HoleMap::new(h, fairwhirl_content::hole_seed(c, i), 0);
            let mut play = HolePlay::new(map.facts());
            while play.finished.is_none() {
                let p = bot::plan(&map, play.ball, play.lie, &bag, Air::default(), false);
                let strike = Strike { power: p.power, ..default() };
                let sit = Situation {
                    club: p.club,
                    lie: play.lie,
                    stance: bot::stance(&map, play.ball, p.heading),
                    skill: bag.skill,
                    intent: default(),
                    assist: default(),
                    kind: ShotKind::Full,
                };
                let (l, _) = resolve(&strike, &sit, &mut Rng::new(shots));
                let sim = Sim::new(play.ball, l, p.heading, Air::default(), Some(map.pin));
                let mut plain = sim.clone();
                plain.finish(&map);
                let mut live = Live::new(sim, &map);
                live.club = p.club;
                let (mut t, mut spare) = (0.0, 0.0);
                while !live.sim.ball.phase.done() {
                    let pace = live.pace();
                    let at = live.sim.ball.pos;
                    let near = at.xz().distance(map.pin) < NEAR_PIN - 1.0 || at.xz().distance(live.end.xz()) < LAST as f64;
                    assert!((1.0..=HASTE).contains(&pace) && (!near || pace == 1.0), "hole {}: {pace} at {at}", i + 1);
                    spare += pace as f64 / 60.0;
                    while spare >= STEP && !live.sim.ball.phase.done() {
                        spare -= STEP;
                        live.sim.step(&map, &mut |_| {});
                    }
                    t += 1.0 / 60.0;
                }
                assert_eq!(live.sim.ball.pos.to_array().map(f64::to_bits), plain.ball.pos.to_array().map(f64::to_bits));
                (whole, shown, shots) = (whole + plain.time, shown + t, shots + 1);
                most = most.max(plain.time - t);
                if play.strokes == 0 && h.par > 3 {
                    let ground = plain.time - live.land_time;
                    drives = (drives.0 + ground, drives.1 + ground - (plain.time - t), drives.2 + 1);
                }
                play.apply(&live.sim, p.club, &l, p.heading, &map, PuttRule { putting: Putting::None, ..default() });
            }
        }
        println!("{shots} shots, {whole:.0} s on their way, {shown:.0} s as shown, at most {most:.1} s less for one");
        let n = drives.2 as f64;
        println!("{n} drives roll {:.1} s each, {:.1} s as shown", drives.0 / n, drives.1 / n);
        assert!(shown < whole - 30.0, "{whole:.0} {shown:.0}");
    }

    /// Two friends take turns: each hole goes into the book of whoever played it.
    #[test]
    fn a_group_round_keeps_two_books() {
        let mut w = World::new();
        w.init_resource::<Messages<Toast>>();
        w.run_system_once(|mut toasts: MessageWriter<Toast>| {
            let book = Book {
                courses: fairwhirl_content::courses(),
                golfers: fairwhirl_content::golfers(),
                awards: fairwhirl_content::awards::achievements(),
            };
            let mut me = Profile { id: 5, name: "Eric".into(), ..default() };
            let mut crew = Roster::default();
            let sam = crew.add(&me, Profile { name: "Sam".into(), ..default() });
            let seat = |who, name: &str| Player {
                who,
                name: name.into(),
                colour: 0,
                golfer: "juno".into(),
                card: Card::default(),
                number: 1,
                gain: Gain::default(),
                level: (1, 0, 250),
                whole: true,
                rules: vec![],
                tees: default(),
                felt: default(),
                previews: 0,
                help: None,
                news: false,
                facts: vec![],
                bot: None,
                extra: vec![],
                team: None,
                tries: vec![],
                view: default(),
                real: true,
                rule: default(),
            };
            let mut players = [seat(5, "Eric"), seat(sam, "Sam")];
            let hole = |score| Fact::Hole {
                at: fairwhirl_core::bests::Scene {
                    course: "c".into(),
                    hole: 0,
                    rule: default(),
                    sensor: false,
                    counts: true,
                    help: None,
                },
                result: HoleResult { par: 4, score, putts: 1, penalties: 0, gir: true, fairway: None, putting: Putting::None },
            };
            for (i, score) in [(0, 4), (1, 3), (0, 5), (1, 3)] {
                crew.turn_to(&mut me, players[i].who);
                Ledger { profile: &mut me, book: &book, player: &mut players[i], group: true }.add(&hole(score), &mut toasts);
            }
            // Out of turn: nobody's book changes.
            let gain = Ledger { profile: &mut me, book: &book, player: &mut players[0], group: true }.add(&hole(2), &mut toasts);
            assert!(gain.is_empty());
            crew.turn_to(&mut me, 5);
            assert_eq!((me.progress.value(Metric::Holes), me.progress.value(Metric::Birdies)), (2.0, 0.0));
            let other = crew.find(&me, sam).unwrap();
            assert_eq!((other.progress.value(Metric::Holes), other.progress.value(Metric::Birdies)), (2.0, 2.0));
            assert!(players[1].gain.xp > players[0].gain.xp);
        })
        .unwrap();
        let mut said = w.resource_mut::<Messages<Toast>>();
        let all: Vec<_> = said.drain().collect();
        assert!(!all.is_empty() && all.iter().all(|t| t.title.starts_with("Eric: ") || t.title.starts_with("Sam: ")));
    }
}
