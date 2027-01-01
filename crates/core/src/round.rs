// SPDX-License-Identifier: Apache-2.0
//! Rules and scoring for a round of golf.

use crate::{Club, Ground, Launch, Phase, Sim, Surface, units::Units};
use alloc::{format, string::String, vec::Vec};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// What happens once the ball is on the green.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Putting {
    /// The hole ends and putts are added from the distance.
    #[default]
    None,
    AlwaysOne,
    AlwaysTwo,
    /// Inside this many metres the putt is given, for one stroke.
    Gimme(f64),
    /// Putt with whatever the player swings with.
    OnScreen,
    /// Putt a real ball into the sensor.
    Real,
    /// The player says how many it were.
    Own,
}

/// Up to this far counts as one putt when putts are added for you.
pub const ONE_PUTT: f64 = 2.5;
/// A putt that nobody misses, metres.
pub const SHORT_PUTT: f64 = 0.6;
/// Up to this far counts as two.
pub const TWO_PUTTS: f64 = 18.0;
/// From this near a chip can be added too, metres.
pub const CHIP: f64 = 20.0;

/// What can be chosen for these distances and for a gimme, metres.
pub const ONES: [f64; 7] = [1.0, 1.5, 2.0, ONE_PUTT, 3.0, 4.0, 5.0];
pub const TWOS: [f64; 7] = [6.0, 9.0, 12.0, 15.0, TWO_PUTTS, 25.0, 30.0];
pub const GIMMES: [f64; 9] = [SHORT_PUTT, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0];

impl Putting {
    pub const CHOICES: [Putting; 7] = [
        Putting::None,
        Putting::AlwaysOne,
        Putting::AlwaysTwo,
        Putting::Own,
        Putting::Gimme(3.0),
        Putting::OnScreen,
        Putting::Real,
    ];
    /// The same choice, whatever its distance.
    pub fn like(self, o: Self) -> bool {
        core::mem::discriminant(&self) == core::mem::discriminant(&o)
    }
    pub fn next(self) -> Self {
        let at = Self::CHOICES.iter().position(|p| p.like(self)).unwrap_or(0);
        Self::CHOICES[(at + 1) % Self::CHOICES.len()]
    }
    pub fn label(self) -> &'static str {
        match self {
            Putting::None => "Auto-putt",
            Putting::AlwaysOne => "Always one putt",
            Putting::AlwaysTwo => "Always two putts",
            Putting::Gimme(_) => "Gimmes",
            Putting::OnScreen => "Putt on screen",
            Putting::Real => "Real putts",
            Putting::Own => "Count your own",
        }
    }
    /// One line that says exactly what will be added.
    pub fn rule(self, u: Units) -> String {
        match self {
            Putting::None => format!(
                "On the green the hole is over. 1 putt inside {}, 2 inside {}, otherwise 3.",
                u.putt(ONE_PUTT),
                u.putt(TWO_PUTTS)
            ),
            Putting::AlwaysOne => "On the green the hole is over and 1 putt is added.".into(),
            Putting::AlwaysTwo => "On the green the hole is over and 2 putts are added.".into(),
            Putting::Gimme(d) => format!("Inside {} the putt is given, for 1 stroke. Longer putts are played.", u.putt(d)),
            Putting::OnScreen => "Putt in the game, with a finger, mouse, keys or controller.".into(),
            Putting::Real => "Putt a real ball. Your launch monitor must be able to read putts.".into(),
            Putting::Own => "Putt wherever you like, then say how many it were.".into(),
        }
    }
    /// Putts to add from here, or `None` if the player putts it.
    pub fn given(self, distance: f64) -> Option<u32> {
        match self {
            Putting::None if distance <= ONE_PUTT => Some(1),
            Putting::None if distance <= TWO_PUTTS => Some(2),
            Putting::None => Some(3),
            Putting::AlwaysOne => Some(1),
            Putting::AlwaysTwo => Some(2),
            Putting::Gimme(d) if distance <= d => Some(1),
            _ => None,
        }
    }
    pub fn played_by_hand(self) -> bool {
        matches!(self, Putting::Gimme(_) | Putting::OnScreen | Putting::Real)
    }
    /// The game adds the putts.
    pub fn added(self) -> bool {
        matches!(self, Putting::None | Putting::AlwaysOne | Putting::AlwaysTwo)
    }
}

/// Where a hole starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tees {
    #[default]
    Back,
    Middle,
    Front,
}

impl Tees {
    pub const ALL: [Tees; 3] = [Tees::Back, Tees::Middle, Tees::Front];

    pub fn label(self) -> &'static str {
        match self {
            Tees::Back => "Back tees",
            Tees::Middle => "Middle tees",
            Tees::Front => "Front tees",
        }
    }
}

/// The longest tees that suit somebody whose good drives carry `reach`. `holes` are par and length from each tee.
/// `None` where all tees are the same.
pub fn tees_for(reach: f64, holes: impl Iterator<Item = (u32, [f64; 3])>) -> Option<Tees> {
    let (mut room, mut long) = (0.0, [0.0; 3]);
    for (par, d) in holes {
        // The usual advice of about 26 drives for eighteen holes, shared out by par.
        room += reach * [0.75, 1.5, 2.1][par.clamp(3, 5) as usize - 3];
        (0..3).for_each(|i| long[i] += d[i]);
    }
    let fits = Tees::ALL.into_iter().find(|t| long[*t as usize] <= room).unwrap_or(Tees::Front);
    (long[0] - long[2] > 1.0).then_some(fits)
}

/// How a score is made: the putting rule, and the tee it was played from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PuttRule {
    pub putting: Putting,
    /// Treat the fringe as green.
    pub fringe: bool,
    #[serde(default)]
    pub tees: Tees,
    /// A putt from closer than [`SHORT_PUTT`] is given, for one stroke. Scores count alike with it.
    #[serde(default)]
    pub short: bool,
    /// Up to where one and two putts are added. None: the usual distances.
    #[serde(default)]
    pub one: Option<f64>,
    #[serde(default)]
    pub two: Option<f64>,
    /// Where putts are added, a chip from close by is added too.
    #[serde(default)]
    pub chip: bool,
    #[serde(default)]
    pub limit: Limit,
}

impl PuttRule {
    /// Putts to add from here, or `None` if the player putts it.
    pub fn given(self, distance: f64) -> Option<u32> {
        let short = self.short && self.putting.played_by_hand() && distance <= SHORT_PUTT;
        match self.putting {
            Putting::None if distance <= self.one() => Some(1),
            Putting::None if distance <= self.two() => Some(2),
            Putting::None => Some(3),
            p => p.given(distance).or(short.then_some(1)),
        }
    }
    pub fn one(self) -> f64 {
        self.one.unwrap_or(ONE_PUTT)
    }
    pub fn two(self) -> f64 {
        self.two.unwrap_or(TWO_PUTTS)
    }
    /// The distances are not the usual ones.
    pub fn measured(self) -> bool {
        self.one() != ONE_PUTT || self.two() != TWO_PUTTS
    }
    /// One line that says exactly what will be added.
    pub fn says(self, u: Units) -> String {
        let mut out = match self.putting {
            Putting::None => {
                let (one, two) = (u.putt(self.one()), u.putt(self.two()));
                format!("On the green the hole is over. 1 putt inside {one}, 2 inside {two}, otherwise 3.")
            }
            p => p.rule(u),
        };
        if self.chip && self.putting.added() {
            out += &format!(" Inside {} on grass a chip is added too.", u.putt(CHIP));
        }
        out
    }
}

/// How many strokes a hole may take before it is given up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    #[default]
    Usual,
    Double,
    Five,
    Three,
    Never,
}

impl Limit {
    pub const ALL: [Limit; 5] = [Limit::Usual, Limit::Double, Limit::Five, Limit::Three, Limit::Never];

    pub fn label(self) -> &'static str {
        match self {
            Limit::Usual => "Double par and 3",
            Limit::Double => "Double par",
            Limit::Five => "5 over par",
            Limit::Three => "3 over par",
            Limit::Never => "Never",
        }
    }
    pub fn strokes(self, par: u32) -> Option<u32> {
        match self {
            Limit::Usual => Some(par * 2 + 3),
            Limit::Double => Some(par * 2),
            Limit::Five => Some(par + 5),
            Limit::Three => Some(par + 3),
            Limit::Never => None,
        }
    }
    /// What a hole costs that somebody gives up by hand, after so many strokes.
    pub fn picked_up(self, par: u32, score: u32) -> u32 {
        self.strokes(par).unwrap_or(par * 2 + 3).max(score)
    }
}

/// The facts of one hole that the rules need.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleFacts {
    pub par: u32,
    pub tee: DVec3,
    pub pin: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    InPlay,
    /// Water: one stroke, drop near where it crossed.
    Water,
    /// Out of bounds or lost: one stroke, replay.
    OutOfBounds,
    Holed,
    /// Putts added by the putting rule.
    Conceded(u32),
    /// Reached the stroke limit.
    PickedUp,
}

/// One hole in progress.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolePlay {
    pub facts: HoleFacts,
    pub ball: DVec3,
    pub lie: Surface,
    pub strokes: u32,
    pub penalties: u32,
    pub putts: u32,
    pub finished: Option<Outcome>,
    /// Shots taken, for the scorecard and progress.
    pub shots: Vec<ShotRecord>,
    /// Strokes when the ball first reached the green.
    pub on_in: Option<u32>,
    /// The other place to drop after a ball in the water, until the next stroke.
    pub drop: Option<DropZone>,
    /// The last ball lay against a wall and was moved away from it, without a penalty.
    pub freed: bool,
}

/// A second place to drop, for the same stroke.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DropZone {
    pub at: DVec3,
    /// This one is past the water.
    pub past: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotRecord {
    pub club: Club,
    pub carry: f64,
    pub total: f64,
    /// Metres right of the aim line at rest.
    pub offline: f64,
    pub speed: f64,
    pub from: Surface,
    pub end: Surface,
    /// Distance to the pin at rest.
    pub left: f64,
    pub outcome: Outcome,
}

impl HolePlay {
    pub fn new(facts: HoleFacts) -> Self {
        Self {
            facts,
            ball: facts.tee,
            lie: Surface::Tee,
            strokes: 0,
            penalties: 0,
            putts: 0,
            finished: None,
            shots: Vec::new(),
            on_in: None,
            drop: None,
            freed: false,
        }
    }
    pub fn to_pin(&self) -> f64 {
        DVec2::new(self.ball.x, self.ball.z).distance(self.facts.pin)
    }
    pub fn score(&self) -> u32 {
        self.strokes + self.penalties
    }
    fn on_green(&self, rule: PuttRule) -> bool {
        self.lie == Surface::Green || (rule.fringe && self.lie == Surface::Fringe)
    }

    /// Takes the other place to drop, or goes back to the first one.
    pub fn swap_drop(&mut self, ground: &impl Ground) -> bool {
        let Some(d) = self.drop.filter(|_| self.finished.is_none()) else { return false };
        self.drop = Some(DropZone { at: self.ball, past: !d.past });
        self.ball = d.at;
        self.lie = ground.surface(d.at.x, d.at.z);
        true
    }

    /// Applies a finished shot. `heading` is the aim line.
    pub fn apply(
        &mut self,
        sim: &Sim,
        club: Club,
        launch: &Launch,
        heading: f64,
        ground: &impl Ground,
        rule: PuttRule,
    ) -> Outcome {
        if self.finished.is_some() {
            return Outcome::InPlay;
        }
        let from = self.lie;
        self.drop = None;
        self.freed = false;
        self.strokes += 1;
        if club == Club::Putter {
            self.putts += 1;
        }
        let rest = sim.ball.pos;
        let mut outcome = Outcome::InPlay;
        let mut end = ground.surface(rest.x, rest.z);
        match sim.ball.phase {
            Phase::Holed => {
                outcome = Outcome::Holed;
                end = Surface::Green;
                self.finished = Some(outcome);
                self.on_in.get_or_insert(self.strokes + self.penalties);
            }
            Phase::Water => {
                self.penalties += 1;
                outcome = Outcome::Water;
                end = Surface::Water;
                self.ball = drop_point(sim.last_dry, self.facts.pin, ground).unwrap_or(sim.start);
                self.lie = ground.surface(self.ball.x, self.ball.z);
                self.drop = past_water(self.ball, self.facts.pin, ground).map(|at| DropZone { at, past: true });
            }
            Phase::Lost => {
                self.penalties += 1;
                outcome = Outcome::OutOfBounds;
            }
            _ => {
                self.ball = rest;
                self.lie = end;
            }
        }
        let left = if outcome == Outcome::Holed { 0.0 } else { self.to_pin() };
        let here = DVec2::new(self.ball.x, self.ball.z);
        if self.finished.is_none() && self.on_green(rule) && !wrong_green(here, self.facts.pin, ground) {
            self.on_in.get_or_insert(self.strokes + self.penalties);
            if let Some(n) = rule.given(left) {
                outcome = self.concede(n);
            }
        } else if self.finished.is_none() && self.chips(rule) {
            outcome = self.chip_in(rule);
        }
        if let Some(most) = rule.limit.strokes(self.facts.par)
            && (self.finished.is_none() && self.score() >= most || rule.limit != Limit::Usual && self.score() > most)
        {
            // A drop or the added putts may have gone past it.
            self.strokes -= (self.score() - most).min(self.strokes);
            outcome = Outcome::PickedUp;
            self.finished = Some(outcome);
        }
        let d = rest - sim.start;
        self.shots.push(ShotRecord {
            club,
            carry: sim.carry(),
            total: sim.total(),
            offline: d.x * libm::cos(heading) + d.z * libm::sin(heading),
            speed: launch.speed,
            from,
            end,
            left,
            outcome,
        });
        if outcome == Outcome::InPlay
            && let Some(p) = relief(self.ball, self.facts.pin, ground)
        {
            (self.ball, self.lie, self.freed) = (p, ground.surface(p.x, p.z), true);
        }
        outcome
    }

    fn concede(&mut self, putts: u32) -> Outcome {
        self.strokes += putts;
        self.putts += putts;
        let outcome = Outcome::Conceded(putts);
        self.finished = Some(outcome);
        outcome
    }

    /// Near enough for the chip that is added.
    fn chips(&self, rule: PuttRule) -> bool {
        rule.chip
            && rule.putting.added()
            && self.to_pin() <= CHIP
            && matches!(self.lie, Surface::Fringe | Surface::Fairway | Surface::FirstCut | Surface::Rough)
    }

    /// One chip, and the putts that come after most of them.
    fn chip_in(&mut self, rule: PuttRule) -> Outcome {
        self.strokes += 1;
        self.on_in.get_or_insert(self.strokes + self.penalties);
        self.concede(if rule.putting == Putting::AlwaysOne { 1 } else { 2 })
    }

    /// Applies a rule changed mid-hole, so a ball already on the green can end the hole.
    pub fn recheck(&mut self, rule: PuttRule) -> Option<Outcome> {
        if self.finished.is_some() || self.strokes == 0 {
            return None;
        }
        if !self.on_green(rule) {
            return self.chips(rule).then(|| self.chip_in(rule));
        }
        let n = rule.given(self.to_pin())?;
        Some(self.concede(n))
    }

    /// The player has counted these putts.
    pub fn putted(&mut self, putts: u32, rule: PuttRule) -> Option<Outcome> {
        let there = self.counts(rule);
        there.then(|| self.concede(putts))
    }

    /// The ball lies where the player counts the putts.
    pub fn counts(&self, rule: PuttRule) -> bool {
        self.finished.is_none() && self.strokes > 0 && rule.putting == Putting::Own && self.on_green(rule)
    }

    pub fn result(&self, putting: Putting) -> HoleResult {
        HoleResult {
            par: self.facts.par,
            score: self.score(),
            putts: self.putts,
            penalties: self.penalties,
            gir: self.on_in.is_some_and(|n| n + 2 <= self.facts.par),
            fairway: (self.facts.par > 3).then(|| {
                self.shots.first().is_some_and(|s| matches!(s.end, Surface::Fairway | Surface::Green | Surface::Fringe))
            }),
            putting,
        }
    }
}

fn can_drop(p: DVec2, ground: &impl Ground) -> bool {
    ground.water(p.x, p.y).is_none()
        && !ground.out_of_bounds(p.x, p.y)
        && !matches!(ground.surface(p.x, p.y), Surface::Water | Surface::Rock | Surface::Sand | Surface::Beach)
        && ground.normal(p.x, p.y).y > 0.94
        && has_room(p, ground)
}

/// How far from the ball whoever plays it stands, metres, on either side and whatever they aim at.
const STANCE: f64 = 0.75;

/// No bush at the ball or where somebody would stand to play it.
fn can_stand(p: DVec2, ground: &impl Ground) -> bool {
    let round = (0..16).map(|i| DVec2::from_angle(i as f64 * core::f64::consts::FRAC_PI_8) * STANCE);
    let free = |q: DVec2| [0.6, 0.9, 1.2].iter().all(|up| !ground.thicket(DVec3::new(q.x, ground.height(q.x, q.y) + up, q.y)));
    free(p) && round.into_iter().all(|d| free(p + d))
}

/// No wall in the way of a swing, of whoever stands at the ball or of a look at it, and no bush to stand in.
pub fn has_room(p: DVec2, ground: &impl Ground) -> bool {
    let floor = DVec3::new(p.x, ground.height(p.x, p.y), p.y);
    let free = |up: f64, way: DVec3| ground.wall(floor + DVec3::Y * up, floor + DVec3::Y * up + way).is_none();
    let round = (0..16).map(|i| DVec2::from_angle(i as f64 * core::f64::consts::FRAC_PI_8) * 2.2);
    free(0.25, DVec3::Y * 3.0)
        && round.into_iter().all(|d| [0.25, 1.2].iter().all(|up| free(*up, DVec3::new(d.x, 0.0, d.y))))
        && can_stand(p, ground)
}

/// Metres of other ground between a ball on a green and the hole that make it the green of another hole. One that bends
/// round a bunker has less, and a green that two holes share has none.
const APART: f64 = 20.0;

/// Whether this is the green of another hole. Nobody may play from there.
fn wrong_green(p: DVec2, pin: DVec2, ground: &impl Ground) -> bool {
    let long = p.distance(pin);
    if !matches!(ground.surface(p.x, p.y), Surface::Green | Surface::Fringe) || long < APART {
        return false;
    }
    let mut off = 0.0;
    (1..=(long / 0.5) as usize).any(|i| {
        let q = p + (pin - p) * (i as f64 * 0.5 / long);
        off = if matches!(ground.surface(q.x, q.y), Surface::Green | Surface::Fringe) { 0.0 } else { off + 0.5 };
        off > APART
    })
}

/// The nearest place with room to play a ball that lies against a wall, in a bush or on the green of another hole, no
/// nearer the hole.
/// `None` where the ball can be played as it lies.
pub fn relief(ball: DVec3, pin: DVec2, ground: &impl Ground) -> Option<DVec3> {
    let at = DVec2::new(ball.x, ball.z);
    let other = wrong_green(at, pin, ground);
    if has_room(at, ground) && !other {
        return None;
    }
    let lie = ground.surface(at.x, at.y);
    let good = |p: DVec2| {
        let s = ground.surface(p.x, p.y);
        p.distance(pin) >= at.distance(pin)
            && (can_drop(p, ground) || s == lie && ground.water(p.x, p.y).is_none() && has_room(p, ground))
            && (s != Surface::Green || lie == Surface::Green && !other)
            && (s != Surface::Fringe || !other)
    };
    let away = (at - pin).normalize_or(DVec2::X);
    let turn = |i: usize| DVec2::from_angle((i.div_ceil(2) as f64) * if i.is_multiple_of(2) { 0.2 } else { -0.2 }).rotate(away);
    // From the middle of a large green it is far to its edge.
    let places = (1..if other { 120 } else { 60 })
        .flat_map(|ring| (0..32).map(move |i| (ring as f64 * 0.4, i)))
        .map(|(far, i)| at + turn(i) * far);
    let on = |p: DVec2, up: f64| DVec3::new(p.x, ground.height(p.x, p.y) + up, p.y);
    // On the same side of the wall if there is a place.
    let near = places.filter(|p| good(*p));
    let first = near.clone().find(|p| ground.wall(on(at, 0.25), on(*p, 0.25)).is_none());
    first.or_else(|| near.clone().next()).map(|p| on(p, 0.0))
}

/// The first good place past the water on the way from `ball` to the pin, never on the green.
/// `None` if no water is in the way.
pub fn past_water(ball: DVec3, pin: DVec2, ground: &impl Ground) -> Option<DVec3> {
    let from = DVec2::new(ball.x, ball.z);
    let far = from.distance(pin);
    let ahead = (pin - from).normalize_or(DVec2::X);
    let mut wet = false;
    for step in 1..far as usize {
        let on_line = from + ahead * step as f64;
        wet |= ground.water(on_line.x, on_line.y).is_some();
        if !wet || ground.water(on_line.x, on_line.y).is_some() {
            continue;
        }
        for side in [0.0, 3.0, -3.0, 6.0, -6.0, 9.0, -9.0, 12.0, -12.0] {
            let p = on_line + ahead.perp() * side;
            // Clear of the edge, so that there is room to stand.
            let room = (0..8).all(|i| {
                let q = p + DVec2::from_angle(i as f64 * core::f64::consts::FRAC_PI_4) * 1.5;
                ground.water(q.x, q.y).is_none()
            });
            if room && can_drop(p, ground) && ground.surface(p.x, p.y) != Surface::Green {
                return Some(DVec3::new(p.x, ground.height(p.x, p.y), p.y));
            }
        }
    }
    None
}

/// A dry, playable spot near where the ball crossed into the water, no nearer the hole.
pub fn drop_point(crossed: DVec3, pin: DVec2, ground: &impl Ground) -> Option<DVec3> {
    let c = DVec2::new(crossed.x, crossed.z);
    let away = (c - pin).normalize_or(DVec2::X);
    for ring in 0..40 {
        for turn in 0..16 {
            let side = if turn % 2 == 0 { 1.0 } else { -1.0 };
            let a = side * (turn / 2) as f64 * 0.2;
            let dir = DVec2::from_angle(a).rotate(away);
            let p = c + dir * (1.5 + ring as f64 * 1.5);
            if can_drop(p, ground) {
                return Some(DVec3::new(p.x, ground.height(p.x, p.y), p.y));
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleResult {
    pub par: u32,
    pub score: u32,
    pub putts: u32,
    pub penalties: u32,
    pub gir: bool,
    pub fairway: Option<bool>,
    pub putting: Putting,
}

impl HoleResult {
    pub fn to_par(&self) -> i32 {
        self.score as i32 - self.par as i32
    }
    /// Stableford: two for a par, one more for each stroke less.
    pub fn points(&self) -> u32 {
        (2 - self.to_par()).max(0) as u32
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub holes: Vec<HoleResult>,
}

impl Card {
    pub fn total(&self) -> u32 {
        self.holes.iter().map(|h| h.score).sum()
    }
    pub fn to_par(&self) -> i32 {
        self.holes.iter().map(HoleResult::to_par).sum()
    }
    /// Over par for a par of 72. By par and not by holes: one over on a par 3 is more than one over on a par 5.
    pub fn pace(&self) -> f64 {
        self.to_par() as f64 * 72.0 / self.holes.iter().map(|h| h.par).sum::<u32>().max(1) as f64
    }
    pub fn stableford(&self) -> u32 {
        self.holes.iter().map(HoleResult::points).sum()
    }
    /// The putting rule used, or `None` if it changed during the round.
    pub fn putting(&self) -> Option<Putting> {
        let first = self.holes.first()?.putting;
        self.holes.iter().all(|h| h.putting == first).then_some(first)
    }
    /// Shown beside every score.
    pub fn putting_label(&self) -> &'static str {
        match self.putting() {
            Some(p) => p.label(),
            None if self.holes.is_empty() => "",
            None => "Mixed putting",
        }
    }
}

pub fn score_name(score: u32, par: u32) -> &'static str {
    if score == 1 {
        return "Hole in one";
    }
    match score as i32 - par as i32 {
        ..=-4 => "Condor",
        -3 => "Albatross",
        -2 => "Eagle",
        -1 => "Birdie",
        0 => "Par",
        1 => "Bogey",
        2 => "Double bogey",
        3 => "Triple bogey",
        _ => "Hole complete",
    }
}

pub fn par_text(to_par: i32) -> String {
    match to_par {
        0 => "E".into(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    }
}

/// Match play standing after some holes. Positive means the first side leads.
pub fn match_status(a: &[u32], b: &[u32], holes: usize) -> (i32, bool) {
    let mut up = 0;
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        up += (*y as i32 - *x as i32).signum();
        if up.unsigned_abs() as usize > holes.saturating_sub(i + 1) {
            return (up, true);
        }
    }
    (up, a.len().min(b.len()) >= holes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Air,
        ground::{Flat, Wall},
    };
    use alloc::vec;

    struct Pond;
    impl Ground for Pond {
        fn height(&self, _: f64, z: f64) -> f64 {
            if (-60.0..-40.0).contains(&z) { -2.0 } else { 0.0 }
        }
        fn surface(&self, x: f64, z: f64) -> Surface {
            if self.water(x, z).is_some() { Surface::Water } else { Surface::Fairway }
        }
        fn water(&self, _: f64, z: f64) -> Option<f64> {
            (-60.0..-40.0).contains(&z).then_some(-0.4)
        }
    }

    fn facts(d: f64) -> HoleFacts {
        HoleFacts { par: 3, tee: DVec3::ZERO, pin: DVec2::new(0.0, -d) }
    }

    fn play(h: &mut HolePlay, g: &impl Ground, l: Launch, c: Club, r: PuttRule) -> Outcome {
        let mut s = Sim::new(h.ball, l, 0.0, Air::default(), Some(h.facts.pin));
        s.finish(g);
        h.apply(&s, c, &l, 0.0, g, r)
    }

    #[test]
    fn no_putting_ends_the_hole_from_distance() {
        for (d, n) in [(1.0, 1), (10.0, 2), (30.0, 3)] {
            assert_eq!(Putting::None.given(d), Some(n));
        }
        let mut h = HolePlay::new(facts(100.0));
        let rule = PuttRule::default();
        let l = Launch { speed: 30.0, angle: 30.0, spin: 6000.0, ..Default::default() };
        let o = play(&mut h, &Flat(Surface::Green), l, Club::Sand, rule);
        assert!(matches!(o, Outcome::Conceded(_)));
        assert_eq!(h.score(), 1 + h.putts);
        assert!(h.finished.is_some());
        let before = h.score();
        play(&mut h, &Flat(Surface::Green), l, Club::Sand, rule);
        assert_eq!(h.score(), before, "a finished hole takes no more strokes");
    }

    /// Only for putts that are played, and scores with it are kept with the others.
    #[test]
    fn a_short_putt_can_be_given() {
        // Who counts the putts counts this one too.
        for putting in Putting::CHOICES.into_iter().filter(|p| *p != Putting::Own) {
            let off = PuttRule { putting, ..Default::default() };
            let on = PuttRule { short: true, ..off };
            assert_eq!(off.given(0.5), putting.given(0.5));
            assert_eq!(on.given(0.5), Some(off.given(0.5).unwrap_or(1)));
            assert_eq!(on.given(0.7), off.given(0.7));
            assert_eq!(crate::bests::rule_key(on), crate::bests::rule_key(off));
        }
    }

    #[test]
    fn the_distances_for_added_putts_can_be_chosen() {
        let usual = PuttRule::default();
        assert_eq!((usual.given(2.4), usual.given(17.0), usual.given(19.0)), (Some(1), Some(2), Some(3)));
        assert_eq!(usual.says(Units::Yards), Putting::None.rule(Units::Yards));
        let own = PuttRule { one: Some(1.0), two: Some(9.0), ..usual };
        assert_eq!((own.given(0.9), own.given(2.4), own.given(9.5)), (Some(1), Some(2), Some(3)));
        let told = PuttRule { one: Some(ONE_PUTT), ..usual };
        assert!(own.measured() && !told.measured());
        let key = crate::bests::rule_key;
        assert_eq!(key(told), key(usual), "the usual distance is no other rule");
        assert_ne!(key(own), key(usual));
        // What was saved before there was a choice.
        let old: PuttRule = serde_json::from_str(r#"{"putting":"None","fringe":true}"#).unwrap();
        assert_eq!(old, PuttRule { fringe: true, ..usual });
    }

    /// Lands 40 m on in grass, some way from the pin.
    fn chipped(d: f64, ground: Surface, rule: PuttRule) -> HolePlay {
        let mut h = HolePlay::new(HoleFacts { pin: DVec2::new(d, -150.0), ..facts(150.0) });
        h.ball = DVec3::new(0.0, 0.0, -150.0);
        let tap = Launch { speed: 0.3, angle: 1.0, ..Default::default() };
        play(&mut h, &Flat(ground), tap, Club::Lob, rule);
        h
    }

    #[test]
    fn the_last_chip_can_be_added_too() {
        let rule = PuttRule { chip: true, ..Default::default() };
        let near = chipped(12.0, Surface::Rough, rule);
        assert_eq!((near.score(), near.putts, near.on_in), (4, 2, Some(2)), "a stroke, a chip and two putts");
        assert_eq!(chipped(12.0, Surface::Rough, PuttRule { putting: Putting::AlwaysOne, ..rule }).score(), 3);
        assert_eq!(chipped(25.0, Surface::Rough, rule).finished, None, "too far");
        assert_eq!(chipped(12.0, Surface::Sand, rule).finished, None, "out of the sand it is played");
        assert_eq!(chipped(12.0, Surface::Rough, PuttRule { putting: Putting::OnScreen, ..rule }).finished, None);
        let mut waits = chipped(12.0, Surface::Rough, PuttRule::default());
        assert_eq!(waits.finished, None);
        assert_eq!(waits.recheck(rule), Some(Outcome::Conceded(2)));
        assert_eq!(chipped(12.0, Surface::Green, rule).score(), 3, "on the green nothing changes");
    }

    #[test]
    fn putts_can_be_counted_by_the_player() {
        let rule = PuttRule { putting: Putting::Own, ..Default::default() };
        let mut h = chipped(12.0, Surface::Green, rule);
        assert!(h.counts(rule) && h.finished.is_none());
        assert_eq!(h.putted(4, rule), Some(Outcome::Conceded(4)));
        assert_eq!((h.score(), h.putts), (5, 4));
        assert_eq!(h.putted(1, rule), None, "only once");
        assert_eq!(chipped(12.0, Surface::Rough, rule).putted(2, rule), None);
    }

    #[test]
    fn a_hole_is_given_up_at_the_chosen_score() {
        let l = Launch { speed: 2.0, angle: 20.0, ..Default::default() };
        for limit in Limit::ALL {
            let rule = PuttRule { limit, ..Default::default() };
            let mut h = HolePlay::new(facts(400.0));
            (0..40).for_each(|_| _ = play(&mut h, &Flat(Surface::Rough), l, Club::Lob, rule));
            assert_eq!(h.finished, limit.strokes(3).map(|_| Outcome::PickedUp), "{limit:?}");
            assert_eq!(h.score(), limit.strokes(3).unwrap_or(40), "{limit:?}");
        }
        // Three added putts do not go past it.
        let rule = PuttRule { limit: Limit::Three, two: Some(6.0), ..Default::default() };
        let mut h = HolePlay::new(facts(400.0));
        h.strokes = 4;
        play(&mut h, &Flat(Surface::Green), l, Club::Lob, rule);
        assert_eq!((h.score(), h.finished), (6, Some(Outcome::PickedUp)));
        assert_eq!((Limit::Never.picked_up(4, 3), Limit::Three.picked_up(4, 9)), (11, 9));
    }

    #[test]
    fn switching_rule_on_the_green_works() {
        let mut h = HolePlay::new(facts(100.0));
        let on = PuttRule { putting: Putting::OnScreen, fringe: false, ..Default::default() };
        let l = Launch { speed: 30.0, angle: 30.0, spin: 6000.0, ..Default::default() };
        assert_eq!(play(&mut h, &Flat(Surface::Green), l, Club::Sand, on), Outcome::InPlay);
        assert!(h.recheck(on).is_none());
        assert_eq!(
            h.recheck(PuttRule { putting: Putting::AlwaysTwo, fringe: false, ..Default::default() }),
            Some(Outcome::Conceded(2))
        );
        assert_eq!(h.score(), 3);
    }

    #[test]
    fn water_costs_one_and_drops_dry() {
        let mut h = HolePlay::new(facts(150.0));
        let l = Launch { speed: 22.0, angle: 35.0, spin: 5000.0, ..Default::default() };
        assert_eq!(play(&mut h, &Pond, l, Club::Sand, PuttRule::default()), Outcome::Water);
        assert_eq!(h.score(), 2);
        assert!(Pond.water(h.ball.x, h.ball.z).is_none());
        assert!(h.ball.z > -41.0, "never nearer the hole than the water");
    }

    /// A wall across the way, 40 m on.
    struct Fence;
    impl Ground for Fence {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.0
        }
        fn surface(&self, _: f64, _: f64) -> Surface {
            Surface::Rough
        }
        fn wall(&self, a: DVec3, b: DVec3) -> Option<Wall> {
            let normal = if a.z > -40.0 { DVec3::Z } else { -DVec3::Z };
            let cut = (a.z + 40.0) * (b.z + 40.0) < 0.0 && a.y.min(b.y) < 1.5;
            cut.then(|| Wall { at: a.lerp(b, (a.z + 40.0) / (a.z - b.z)) + normal * 1e-3, normal, off: DVec2::X })
        }
    }

    /// A round bush as wide as a man is tall, 40 m on.
    struct Bush;
    impl Ground for Bush {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.0
        }
        fn surface(&self, _: f64, _: f64) -> Surface {
            Surface::Rough
        }
        fn thicket(&self, p: DVec3) -> bool {
            p.y < 2.0 && DVec2::new(p.x, p.z + 40.0).length() < 1.0
        }
    }

    #[test]
    fn a_ball_in_a_bush_is_dropped_beside_it() {
        let pin = DVec2::new(0.0, -150.0);
        for (x, z) in [(0.0, -40.0), (1.5, -40.0), (-0.9, -41.2), (0.4, -38.6)] {
            let to = relief(DVec3::new(x, 0.0, z), pin, &Bush).expect("no room");
            let far = DVec2::new(to.x, to.z + 40.0).length();
            assert!((1.6..3.2).contains(&far), "{far:.2} m from the middle");
            assert!(DVec2::new(to.x, to.z).distance(pin) >= DVec2::new(x, z).distance(pin), "nearer the hole");
        }
        assert_eq!(relief(DVec3::new(2.0, 0.0, -40.0), pin, &Bush), None, "there is room beside it");
    }

    /// The hole is 150 m away on a green of its own, and 40 m on there is another one. With `one` they are the same.
    struct Greens {
        one: bool,
    }
    impl Ground for Greens {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.0
        }
        fn surface(&self, x: f64, z: f64) -> Surface {
            let far = |at: f64| DVec2::new(x, z + at).length();
            match far(40.0).min(far(150.0)) {
                d if d < 14.0 => Surface::Green,
                d if d < 15.0 => Surface::Fringe,
                _ if self.one && x.abs() < 5.0 && (-150.0..-40.0).contains(&z) => Surface::Green,
                _ => Surface::Fairway,
            }
        }
    }

    #[test]
    fn nobody_putts_from_the_green_of_another_hole() {
        let l = Launch { speed: 19.0, angle: 45.0, spin: 6000.0, ..Default::default() };
        let twice = PuttRule { putting: Putting::AlwaysTwo, ..Default::default() };
        for rule in [PuttRule::default(), twice] {
            let mut h = HolePlay::new(facts(150.0));
            let ground = Greens { one: false };
            assert_eq!(play(&mut h, &ground, l, Club::Sand, rule), Outcome::InPlay);
            assert_eq!((h.shots[0].end, h.lie, h.freed), (Surface::Green, Surface::Fairway, true), "{}", h.ball);
            assert_eq!((h.score(), h.finished, h.recheck(rule)), (1, None, None), "it costs nothing and ends nothing");
            assert!(h.to_pin() >= h.shots[0].left - 1e-9, "nearer the hole");
            assert!(DVec2::new(h.ball.x, h.ball.z + 40.0).length() < 17.0, "far from that green");
        }
        // A green for two holes, and the right one.
        let mut h = HolePlay::new(facts(150.0));
        play(&mut h, &Greens { one: true }, l, Club::Sand, PuttRule::default());
        assert_eq!((h.lie, h.freed), (Surface::Green, false));
        let at = DVec3::new(3.0, 0.0, -145.0);
        assert_eq!(relief(at, DVec2::new(0.0, -150.0), &Greens { one: false }), None);
    }

    #[test]
    fn a_ball_against_a_wall_is_dropped_away_from_it() {
        let mut h = HolePlay::new(facts(150.0));
        let l = Launch { speed: 24.0, angle: 5.0, ..Default::default() };
        assert_eq!(play(&mut h, &Fence, l, Club::Iron7, PuttRule::default()), Outcome::InPlay);
        assert!(h.freed && h.score() == 1, "it costs nothing");
        assert!((-38.0..-36.0).contains(&h.ball.z) && h.ball.x.abs() < 1.0, "{}", h.ball);
        let short = Launch { speed: 6.0, angle: 20.0, direction: 180.0, ..Default::default() };
        play(&mut h, &Fence, short, Club::Lob, PuttRule::default());
        assert!(!h.freed, "there is room here");
    }

    #[test]
    fn there_is_a_drop_past_the_water_too() {
        let mut h = HolePlay::new(facts(150.0));
        let l = Launch { speed: 22.0, angle: 35.0, spin: 5000.0, ..Default::default() };
        play(&mut h, &Pond, l, Club::Sand, PuttRule::default());
        let (before, score) = (h.ball, h.score());
        assert!(h.swap_drop(&Pond));
        assert!((-70.0..-60.0).contains(&h.ball.z) && h.lie == Surface::Fairway, "{}", h.ball);
        assert!(h.drop.is_some_and(|d| !d.past));
        assert!(h.swap_drop(&Pond) && h.ball == before && h.score() == score, "the same stroke either way");
        // Only until the next stroke, and only if water is in the way.
        let hard = Launch { speed: 40.0, angle: 30.0, spin: 5000.0, ..Default::default() };
        assert_eq!(play(&mut h, &Pond, hard, Club::Iron7, PuttRule::default()), Outcome::InPlay);
        assert!(h.ball.z < -60.0 && !h.swap_drop(&Pond));
        assert_eq!(past_water(h.ball, h.facts.pin, &Pond), None);
    }

    #[test]
    fn long_holes_end() {
        let mut h = HolePlay::new(facts(400.0));
        let l = Launch { speed: 2.0, angle: 20.0, ..Default::default() };
        for _ in 0..40 {
            play(&mut h, &Flat(Surface::Rough), l, Club::Lob, PuttRule::default());
        }
        assert_eq!(h.finished, Some(Outcome::PickedUp));
        assert_eq!(h.score(), 9);
    }

    #[test]
    fn names_and_match_play() {
        assert_eq!(score_name(1, 3), "Hole in one");
        assert_eq!(score_name(3, 4), "Birdie");
        assert_eq!(par_text(-2), "\u{2212}2");
        assert_eq!(match_status(&[3, 3, 3], &[4, 4, 4], 5), (3, true));
        assert_eq!(match_status(&[3, 4], &[4, 3], 18), (0, false));
    }

    #[test]
    fn card_says_which_putting_was_used() {
        let r = |putting| HoleResult { par: 4, score: 4, putts: 2, penalties: 0, gir: true, fairway: Some(true), putting };
        let mut c = Card { holes: vec![r(Putting::None)] };
        assert_eq!(c.putting_label(), "Auto-putt");
        c.holes.push(r(Putting::OnScreen));
        assert_eq!(c.putting_label(), "Mixed putting");
        assert_eq!(c.stableford(), 4);
    }
}
