// SPDX-License-Identifier: Apache-2.0
//! The activity layer: rings, levels, streaks, achievements, records, trends.
//!
//! State changes only through [`Progress::apply`]. Every fact carries a round id
//! and a rising number, so applying the same fact twice does nothing. The date
//! is always passed in, so results never depend on the clock.

use crate::bests::{self, Bests, Feat, Hit, Scene};
use crate::{Club, Rng, Surface, round::Card, round::HoleResult, round::ShotRecord, swing::Contact};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec::Vec,
};
use serde::{Deserialize, Serialize};

/// Days since 1 January 1970, local time.
pub type Day = i32;

/// Weeks run Monday to Sunday.
pub fn week_of(day: Day) -> i32 {
    (day + 3).div_euclid(7)
}
/// 0 is Monday.
pub fn weekday(day: Day) -> usize {
    (day + 3).rem_euclid(7) as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goals {
    pub swings: u32,
    pub good: u32,
    pub minutes: u32,
}

impl Default for Goals {
    fn default() -> Self {
        Self { swings: 40, good: 20, minutes: 20 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DayLog {
    pub swings: u32,
    pub good: u32,
    pub seconds: u32,
    pub holes: u32,
    pub under_par: u32,
    pub xp: u64,
    pub closed: bool,
}

impl DayLog {
    pub fn minutes(&self) -> u32 {
        self.seconds / 60
    }
    /// Swings, good strikes, active minutes, each as a share of the goal.
    pub fn rings(&self, g: &Goals) -> [f32; 3] {
        let f = |v: u32, goal: u32| v as f32 / goal.max(1) as f32;
        [f(self.swings, g.swings), f(self.good, g.good), f(self.minutes(), g.minutes)]
    }
}

/// Things achievements, records and challenges can count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Metric {
    Rounds,
    Holes,
    Swings,
    GoodStrikes,
    PureStrikes,
    PureInARow,
    Birdies,
    Eagles,
    Albatrosses,
    Aces,
    Pars,
    ParsInARow,
    BirdiesInARow,
    BogeyFreeRounds,
    RoundsUnderPar,
    /// Strokes under par in one full round.
    BestUnderPar,
    FairwaysHit,
    GreensHit,
    GreensInARow,
    /// Metres.
    LongestDrive,
    LongestHoleOut,
    /// Metres of carry and roll over a lifetime.
    TotalDistance,
    ChipIns,
    SandSaves,
    HoleOutsFromSand,
    PinsHit,
    DryRounds,
    /// Closest approach on a par 3, centimetres. Lower is better.
    ClosestPin,
    ActiveMinutes,
    RingsClosed,
    PerfectWeeks,
    WeekStreak,
    ChallengesDone,
    Level,
    GolfersUsed,
    CoursesPlayed,
    SensorSwings,
    SensorRounds,
    RangeBalls,
    ClubsUsed,
    WindyRounds,
    Comebacks,
    TourWins,
    MatchWins,
    DailyEvents,
    Photos,
    PuttsHoled,
    LongestPutt,
    OnePuttsInARow,
}

impl Metric {
    pub fn lower_is_better(self) -> bool {
        self == Metric::ClosestPin
    }
    /// Only reachable by putting. Never needed for anything else.
    pub fn needs_putting(self) -> bool {
        matches!(self, Metric::PuttsHoled | Metric::LongestPutt | Metric::OnePuttsInARow)
    }
}

/// An achievement with one threshold per tier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    /// `{}` is replaced by the threshold.
    pub text: String,
    pub metric: Metric,
    pub tiers: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unlock {
    pub id: String,
    /// 1 is the first tier.
    pub tier: u32,
    pub day: Day,
}

/// Where a fact came from. `n` rises by one for each fact in a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub round: u64,
    pub n: u32,
    pub day: Day,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fact {
    /// The club met the ball, m/s.
    Struck {
        club: Club,
        speed: f64,
        at: Scene,
    },
    /// `before` is the distance to the pin before the shot.
    Shot {
        shot: ShotRecord,
        contact: Contact,
        range: bool,
        par: u32,
        stroke: u32,
        pin: bool,
        before: f64,
        at: Scene,
    },
    Hole {
        result: HoleResult,
        at: Scene,
    },
    /// Nine holes of one round under one putting rule.
    Nine {
        back: bool,
        score: u32,
        at: Scene,
    },
    Active {
        seconds: u32,
    },
    /// `by_hole` holds the strokes in the order of the course, if all of it was played under one rule.
    Round {
        card: Card,
        golfer: String,
        wind: f64,
        holes_on_course: u32,
        by_hole: Option<Vec<u32>>,
        at: Scene,
    },
    TourWin,
    MatchWin,
    DailyEvent,
    Photo,
}

/// The few records the first version kept. Read from old saves only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    pub longest_drive: f64,
    pub longest_hole_out: f64,
    pub closest_pin: Option<f64>,
    pub fastest_ball: f64,
    /// Best score to par by course, full rounds only.
    pub best_rounds: BTreeMap<String, i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClubShot {
    pub day: Day,
    pub carry: f32,
    pub offline: f32,
    pub good: bool,
}

/// Shots kept per club for the trend charts.
const TREND: usize = 60;
const FREEZE_EVERY: u32 = 4;
const FREEZE_MAX: u32 = 2;
/// Active days that make a week count.
pub const WEEK_DAYS: u32 = 3;
const DAYS_KEPT: Day = 400;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub goals: Goals,
    pub xp: u64,
    pub days: BTreeMap<Day, DayLog>,
    pub counts: BTreeMap<Metric, f64>,
    pub unlocked: Vec<Unlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub records: Option<Records>,
    pub bests: Bests,
    pub trends: BTreeMap<Club, Vec<ClubShot>>,
    /// Usual ball speed of measured full shots as a share of a tour player's.
    pub pace: Option<f64>,
    pub golfer_xp: BTreeMap<String, u64>,
    pub courses: BTreeSet<String>,
    pub clubs: BTreeSet<Club>,
    pub streak: u32,
    pub best_streak: u32,
    pub freezes: u32,
    /// Last week folded into the streak.
    streak_week: Option<i32>,
    pub challenges_done: BTreeSet<(i32, u8)>,
    challenge_base: BTreeMap<Metric, f64>,
    challenge_week: Option<i32>,
    /// Highest fact number applied per round.
    applied: BTreeMap<u64, u32>,
    runs: BTreeMap<Metric, u32>,
}

/// What just happened, for toasts and the results screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gain {
    pub xp: u64,
    pub level_up: Option<u32>,
    pub unlocks: Vec<Unlock>,
    pub ring_closed: [bool; 3],
    pub day_closed: bool,
    pub challenge: Option<Challenge>,
    /// Every mark set, matched or beaten.
    pub feats: Vec<Feat>,
}

impl Gain {
    pub fn is_empty(&self) -> bool {
        *self == Gain::default()
    }
    pub fn merge(&mut self, o: Gain) {
        self.xp += o.xp;
        self.level_up = o.level_up.or(self.level_up);
        self.unlocks.extend(o.unlocks);
        for i in 0..3 {
            self.ring_closed[i] |= o.ring_closed[i];
        }
        self.day_closed |= o.day_closed;
        self.challenge = o.challenge.or(self.challenge);
        bests::gather(&mut self.feats, o.feats);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Challenge {
    pub slot: u8,
    pub metric: Metric,
    pub goal: f64,
    pub xp: u64,
}

impl Challenge {
    pub fn text(&self) -> String {
        let n = self.goal;
        match self.metric {
            Metric::Holes => format!("Finish {n} holes"),
            Metric::Birdies => format!("Make {n} birdies or better"),
            Metric::GreensHit => format!("Reach {n} greens in regulation"),
            Metric::FairwaysHit => format!("Hit {n} fairways"),
            Metric::PureStrikes => format!("Strike {n} pure shots"),
            Metric::GoodStrikes => format!("Make {n} good strikes"),
            Metric::ActiveMinutes => format!("Play for {n} minutes"),
            Metric::RingsClosed => format!("Close all rings on {n} days"),
            Metric::TotalDistance => format!("Send the ball {:.0} km in total", n / 1000.0),
            _ => format!("Reach {n}"),
        }
    }
}

/// Three challenges a week, the same for everyone. None needs a putt.
pub fn challenges(week: i32) -> [Challenge; 3] {
    let mut r = Rng::new(0xFA1B_u64 ^ (week as i64 as u64).wrapping_mul(7919));
    let pool: [&[(Metric, [f64; 3])]; 3] = [
        &[
            (Metric::Holes, [18.0, 27.0, 36.0]),
            (Metric::ActiveMinutes, [45.0, 60.0, 90.0]),
            (Metric::RingsClosed, [2.0, 3.0, 4.0]),
        ],
        &[
            (Metric::FairwaysHit, [10.0, 16.0, 22.0]),
            (Metric::GreensHit, [9.0, 14.0, 20.0]),
            (Metric::GoodStrikes, [60.0, 90.0, 120.0]),
        ],
        &[
            (Metric::Birdies, [4.0, 7.0, 10.0]),
            (Metric::PureStrikes, [12.0, 20.0, 30.0]),
            (Metric::TotalDistance, [8000.0, 12000.0, 16000.0]),
        ],
    ];
    core::array::from_fn(|i| {
        let (metric, goals) = pool[i][r.below(pool[i].len())];
        let hard = r.below(3);
        Challenge { slot: i as u8, metric, goal: goals[hard], xp: [300, 450, 650][hard] }
    })
}

/// Total XP needed to reach a level. Level 1 is the start.
pub fn xp_for(level: u32) -> u64 {
    let n = level.saturating_sub(1) as u64;
    250 * n + 50 * n * n.saturating_sub(1)
}

pub fn level_of(xp: u64) -> u32 {
    let mut l = 1;
    while l < 200 && xp >= xp_for(l + 1) {
        l += 1;
    }
    l
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recap {
    pub week: i32,
    pub active_days: u32,
    pub swings: u32,
    pub good: u32,
    pub minutes: u32,
    pub holes: u32,
    pub under_par: u32,
    pub xp: u64,
    pub days_closed: u32,
    /// XP compared with the week before.
    pub change: i64,
}

impl Progress {
    /// Learns from a measured shot how far this player hits. Half shots say nothing about it.
    pub fn pace_from(&mut self, share: f64) {
        if share > 0.55 * self.pace.unwrap_or(0.82) {
            self.pace = Some(self.pace.map_or(share, |p| p + 0.2 * (share - p)).clamp(0.35, 1.2));
        }
    }

    pub fn level(&self) -> u32 {
        level_of(self.xp)
    }
    /// Current level, XP into it and XP it takes.
    pub fn level_bar(&self) -> (u32, u64, u64) {
        let l = self.level();
        (l, self.xp - xp_for(l), xp_for(l + 1) - xp_for(l))
    }
    pub fn golfer_level(&self, id: &str) -> u32 {
        level_of(self.golfer_xp.get(id).copied().unwrap_or(0) * 2).min(20)
    }
    pub fn value(&self, m: Metric) -> f64 {
        self.counts.get(&m).copied().unwrap_or(0.0)
    }
    pub fn day(&self, day: Day) -> DayLog {
        self.days.get(&day).copied().unwrap_or_default()
    }
    /// The number the next fact of a round must carry.
    pub fn next_fact(&self, round: u64) -> u32 {
        self.applied.get(&round).map_or(0, |n| n + 1)
    }
    pub fn tier(&self, id: &str) -> u32 {
        self.unlocked.iter().filter(|u| u.id == id).map(|u| u.tier).max().unwrap_or(0)
    }

    /// Moves the few records of the first version into the book of play on screen.
    pub fn move_records(&mut self) {
        let Some(old) = self.records.take() else { return };
        let b = &mut self.bests.screen;
        let more = |slot: &mut Option<f64>, v: f64| {
            if v > 0.0 && slot.is_none_or(|s| v > s) {
                *slot = Some(v);
            }
        };
        more(&mut b.drive, old.longest_drive);
        more(&mut b.hole_out, old.longest_hole_out);
        more(&mut b.ball_speed, old.fastest_ball);
        b.pin = b.pin.into_iter().chain(old.closest_pin).reduce(f64::min);
    }

    fn add(&mut self, m: Metric, v: f64) {
        *self.counts.entry(m).or_default() += v;
    }
    fn best(&mut self, m: Metric, v: f64) {
        let e = self.counts.entry(m).or_insert(v);
        *e = if m.lower_is_better() { e.min(v) } else { e.max(v) };
    }
    fn run(&mut self, m: Metric, hit: bool) {
        let e = self.runs.entry(m).or_default();
        *e = if hit { *e + 1 } else { 0 };
        let n = *e as f64;
        self.best(m, n);
    }

    /// Brings the streak up to date. Call on launch and before showing it.
    pub fn roll_over(&mut self, today: Day) {
        let now = week_of(today);
        let first = self.days.keys().next().map_or(now, |d| week_of(*d));
        let mut w = self.streak_week.map_or(first, |w| w + 1);
        while w < now {
            let active = self.week_days(w);
            if active >= WEEK_DAYS {
                self.streak += 1;
                if self.streak.is_multiple_of(FREEZE_EVERY) && self.freezes < FREEZE_MAX {
                    self.freezes += 1;
                }
                if active == 7 {
                    self.add(Metric::PerfectWeeks, 1.0);
                }
            } else if self.streak > 0 && self.freezes > 0 {
                self.freezes -= 1;
            } else {
                self.streak = 0;
            }
            self.best_streak = self.best_streak.max(self.streak);
            self.streak_week = Some(w);
            w += 1;
        }
        self.best(Metric::WeekStreak, self.best_streak as f64);
        if self.challenge_week != Some(now) {
            self.challenge_week = Some(now);
            self.challenge_base = challenges(now).iter().map(|c| (c.metric, self.value(c.metric))).collect();
        }
        self.days.retain(|d, _| *d >= today - DAYS_KEPT);
    }

    /// Days in a week with any play.
    pub fn week_days(&self, week: i32) -> u32 {
        self.days.iter().filter(|(d, l)| week_of(**d) == week && l.swings > 0).count() as u32
    }
    /// Progress on this week's challenges.
    pub fn challenge_progress(&self, today: Day) -> [(Challenge, f64, bool); 3] {
        let w = week_of(today);
        challenges(w).map(|c| {
            let base = if self.challenge_week == Some(w) { self.challenge_base.get(&c.metric).copied() } else { None };
            let v = self.value(c.metric) - base.unwrap_or(self.value(c.metric));
            (c, v.clamp(0.0, c.goal), self.challenges_done.contains(&(w, c.slot)))
        })
    }

    pub fn recap(&self, week: i32) -> Recap {
        let sum = |w: i32| {
            let mut r = Recap { week: w, ..Default::default() };
            for (_, l) in self.days.iter().filter(|(d, _)| week_of(**d) == w) {
                r.active_days += (l.swings > 0) as u32;
                r.swings += l.swings;
                r.good += l.good;
                r.minutes += l.minutes();
                r.holes += l.holes;
                r.under_par += l.under_par;
                r.xp += l.xp;
                r.days_closed += l.closed as u32;
            }
            r
        };
        let mut r = sum(week);
        r.change = r.xp as i64 - sum(week - 1).xp as i64;
        r
    }

    /// Applies one fact. A stamp already seen changes nothing.
    pub fn apply(&mut self, at: Stamp, fact: &Fact, list: &[Achievement]) -> Gain {
        let mut gain = Gain::default();
        if at.n < self.next_fact(at.round) {
            return gain;
        }
        self.roll_over(at.day);
        self.applied.insert(at.round, at.n);
        let before = self.day(at.day);
        let level = self.level();
        let mut xp = 0u64;
        let mut golfer = None;
        let day = self.days.entry(at.day).or_default();

        match fact {
            Fact::Active { seconds } => {
                day.seconds += (*seconds).min(3600);
                self.add(Metric::ActiveMinutes, (*seconds).min(3600) as f64 / 60.0);
            }
            Fact::Struck { club, speed, at: scene } => gain.feats = self.bests.struck(scene, *club, *speed),
            Fact::Shot { shot, contact, range, par, stroke, pin, before, at: scene } => {
                let putt = shot.club == Club::Putter;
                day.swings += 1;
                day.good += contact.is_good() as u32;
                xp += 2 + if contact.is_good() { 3 } else { 0 } + if *contact == Contact::Perfect { 5 } else { 0 };
                self.add(Metric::Swings, 1.0);
                self.add(Metric::TotalDistance, shot.total);
                if contact.is_good() {
                    self.add(Metric::GoodStrikes, 1.0);
                }
                if *contact == Contact::Perfect {
                    self.add(Metric::PureStrikes, 1.0);
                }
                self.run(Metric::PureInARow, *contact == Contact::Perfect);
                if scene.sensor {
                    self.add(Metric::SensorSwings, 1.0);
                }
                if *range {
                    self.add(Metric::RangeBalls, 1.0);
                }
                if *pin {
                    self.add(Metric::PinsHit, 1.0);
                }
                self.clubs.insert(shot.club);
                self.best(Metric::ClubsUsed, self.clubs.len() as f64);
                if !putt {
                    let t = self.trends.entry(shot.club).or_default();
                    t.push(ClubShot {
                        day: at.day,
                        carry: shot.carry as f32,
                        offline: shot.offline as f32,
                        good: contact.is_good(),
                    });
                    if t.len() > TREND {
                        t.remove(0);
                    }
                }
                let holed = shot.outcome == crate::round::Outcome::Holed;
                if holed && putt {
                    self.add(Metric::PuttsHoled, 1.0);
                    self.best(Metric::LongestPutt, shot.total);
                }
                if holed && !putt {
                    if shot.from != Surface::Tee && shot.total < 40.0 {
                        self.add(Metric::ChipIns, 1.0);
                    }
                    if shot.from == Surface::Sand {
                        self.add(Metric::HoleOutsFromSand, 1.0);
                    }
                    self.best(Metric::LongestHoleOut, shot.total);
                }
                if shot.from == Surface::Sand && !holed && shot.left < 2.0 {
                    self.add(Metric::SandSaves, 1.0);
                }
                let dry = !matches!(shot.end, Surface::Water) && shot.outcome != crate::round::Outcome::OutOfBounds;
                if !range && *stroke == 1 && *par > 3 && dry {
                    self.best(Metric::LongestDrive, shot.total);
                }
                if !range && *stroke == 1 && *par == 3 && (holed || shot.end == Surface::Green) {
                    self.best(Metric::ClosestPin, shot.left * 100.0);
                }
                let hit = Hit {
                    club: shot.club,
                    carry: shot.carry,
                    total: shot.total,
                    before: *before,
                    left: if holed { 0.0 } else { shot.left },
                    from_tee: *stroke == 1,
                    par: *par,
                    in_play: dry,
                    on_green: shot.end == Surface::Green,
                    holed,
                };
                gain.feats = self.bests.stopped(scene, &hit);
            }
            Fact::Nine { back, score, at: scene } => gain.feats = self.bests.nine(scene, *back, *score),
            Fact::Hole { result, at: scene } => {
                gain.feats = self.bests.hole(scene, result.score, result.par, at.round);
                let d = result.to_par();
                day.holes += 1;
                day.under_par += (d < 0) as u32;
                xp += match d {
                    ..=-3 => 400,
                    -2 => 160,
                    -1 => 60,
                    0 => 30,
                    1 => 18,
                    _ => 10,
                };
                self.add(Metric::Holes, 1.0);
                self.add(Metric::Pars, (d == 0) as u32 as f64);
                self.add(Metric::Birdies, (d < 0) as u32 as f64);
                self.add(Metric::Eagles, (d <= -2) as u32 as f64);
                self.add(Metric::Albatrosses, (d <= -3) as u32 as f64);
                self.add(Metric::Aces, (result.score == 1) as u32 as f64);
                self.run(Metric::ParsInARow, d <= 0);
                self.run(Metric::BirdiesInARow, d < 0);
                self.add(Metric::FairwaysHit, (result.fairway == Some(true)) as u32 as f64);
                self.add(Metric::GreensHit, result.gir as u32 as f64);
                self.run(Metric::GreensInARow, result.gir);
                if result.putting.played_by_hand() {
                    self.run(Metric::OnePuttsInARow, result.putts == 1);
                }
            }
            Fact::Round { card, golfer: who, wind, holes_on_course, by_hole, at: scene } => {
                let course = &scene.course;
                let full = card.holes.len() as u32 >= *holes_on_course && !card.holes.is_empty();
                xp += 20 * card.holes.len() as u64;
                golfer = Some(who.clone());
                self.courses.insert(course.clone());
                self.best(Metric::CoursesPlayed, self.courses.len() as f64);
                if full {
                    let to_par = card.to_par();
                    self.add(Metric::Rounds, 1.0);
                    if card.holes.iter().all(|h| h.to_par() <= 0) {
                        self.add(Metric::BogeyFreeRounds, 1.0);
                    }
                    if card.holes.iter().all(|h| h.penalties == 0) {
                        self.add(Metric::DryRounds, 1.0);
                    }
                    if to_par < 0 {
                        self.add(Metric::RoundsUnderPar, 1.0);
                        self.best(Metric::BestUnderPar, -to_par as f64);
                    }
                    if *wind >= 7.0 {
                        self.add(Metric::WindyRounds, 1.0);
                    }
                    if scene.sensor {
                        self.add(Metric::SensorRounds, 1.0);
                    }
                    let half = card.holes.len() / 2;
                    let front: i32 = card.holes[..half].iter().map(HoleResult::to_par).sum();
                    if front > 0 && to_par < 0 {
                        self.add(Metric::Comebacks, 1.0);
                    }
                    if let Some(s) = by_hole {
                        gain.feats = self.bests.round(scene, s);
                    }
                }
            }
            Fact::TourWin => {
                xp += 500;
                self.add(Metric::TourWins, 1.0);
            }
            Fact::MatchWin => {
                xp += 200;
                self.add(Metric::MatchWins, 1.0);
            }
            Fact::DailyEvent => {
                xp += 100;
                self.add(Metric::DailyEvents, 1.0);
            }
            Fact::Photo => self.add(Metric::Photos, 1.0),
        }

        let goals = self.goals;
        let after = self.day(at.day);
        let (a, b) = (before.rings(&goals), after.rings(&goals));
        for i in 0..3 {
            gain.ring_closed[i] = a[i] < 1.0 && b[i] >= 1.0;
            xp += if gain.ring_closed[i] { 40 } else { 0 };
        }
        if !after.closed && b.iter().all(|r| *r >= 1.0) {
            if let Some(d) = self.days.get_mut(&at.day) {
                d.closed = true;
            }
            gain.day_closed = true;
            xp += 80;
            self.add(Metric::RingsClosed, 1.0);
        }
        for (c, v, done) in self.challenge_progress(at.day) {
            if !done && v >= c.goal {
                self.challenges_done.insert((week_of(at.day), c.slot));
                self.add(Metric::ChallengesDone, 1.0);
                xp += c.xp;
                gain.challenge = Some(c);
            }
        }
        if let Some(g) = golfer {
            *self.golfer_xp.entry(g).or_default() += xp;
            self.best(Metric::GolfersUsed, self.golfer_xp.len() as f64);
        }
        self.xp += xp;
        self.best(Metric::Level, self.level() as f64);
        gain.unlocks = self.unlock(at.day, list);
        let bonus: u64 = gain.unlocks.iter().map(|u| 50 * u.tier as u64).sum();
        self.xp += bonus;
        gain.xp = xp + bonus;
        if let Some(d) = self.days.get_mut(&at.day) {
            d.xp += gain.xp;
        }
        let now = self.level();
        gain.level_up = (now > level).then_some(now);
        gain
    }

    fn unlock(&mut self, day: Day, list: &[Achievement]) -> Vec<Unlock> {
        let mut new = Vec::new();
        for a in list {
            let Some(v) = self.counts.get(&a.metric).copied() else { continue };
            let have = self.tier(&a.id);
            for (i, t) in a.tiers.iter().enumerate().skip(have as usize) {
                let hit = if a.metric.lower_is_better() { v <= *t } else { v >= *t };
                if !hit {
                    break;
                }
                let u = Unlock { id: a.id.clone(), tier: i as u32 + 1, day };
                self.unlocked.push(u.clone());
                new.push(u);
            }
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bests::Kind;
    use crate::round::{Outcome, Putting};
    use alloc::vec;

    fn list() -> Vec<Achievement> {
        vec![
            Achievement { id: "swings".into(), name: "".into(), text: "".into(), metric: Metric::Swings, tiers: vec![1.0, 3.0] },
            Achievement {
                id: "pin".into(),
                name: "".into(),
                text: "".into(),
                metric: Metric::ClosestPin,
                tiers: vec![300.0, 50.0],
            },
        ]
    }
    fn shot() -> Fact {
        let shot = ShotRecord {
            club: Club::Driver,
            carry: 200.0,
            total: 220.0,
            offline: 1.0,
            speed: 60.0,
            from: Surface::Tee,
            end: Surface::Fairway,
            left: 150.0,
            outcome: Outcome::InPlay,
        };
        let at = scene();
        Fact::Shot { shot, contact: Contact::Great, range: false, par: 4, stroke: 1, pin: false, before: 370.0, at }
    }
    fn scene() -> Scene {
        Scene { course: "c".into(), hole: 0, rule: Default::default(), sensor: false, counts: true }
    }
    fn at(n: u32, day: Day) -> Stamp {
        Stamp { round: 1, n, day }
    }

    #[test]
    fn repeats_change_nothing() {
        let mut p = Progress::default();
        for n in 0..5 {
            p.apply(at(n, 100), &shot(), &list());
        }
        let snap = p.clone();
        for n in 0..5 {
            assert!(p.apply(at(n, 100), &shot(), &list()).is_empty());
        }
        assert_eq!(p, snap);
        assert_eq!(p.tier("swings"), 2);
        assert_eq!(p.day(100).swings, 5);
    }

    #[test]
    fn rings_close_once() {
        let mut p = Progress { goals: Goals { swings: 2, good: 2, minutes: 1 }, ..Default::default() };
        let a = p.apply(at(0, 5), &shot(), &[]);
        assert_eq!(a.ring_closed, [false; 3]);
        let b = p.apply(at(1, 5), &shot(), &[]);
        assert_eq!(b.ring_closed, [true, true, false]);
        assert!(p.apply(at(2, 5), &Fact::Active { seconds: 60 }, &[]).day_closed);
        assert!(!p.apply(at(3, 5), &shot(), &[]).day_closed);
    }

    #[test]
    fn streak_grows_freezes_and_breaks() {
        let mut p = Progress::default();
        let monday = 7 * 100 - 3;
        assert_eq!(weekday(monday), 0);
        let mut n = 0;
        for w in 0..4 {
            for d in 0..3 {
                p.apply(at(n, monday + w * 7 + d), &shot(), &[]);
                n += 1;
            }
        }
        p.roll_over(monday + 28);
        assert_eq!((p.streak, p.freezes), (4, 1));
        p.roll_over(monday + 35);
        assert_eq!((p.streak, p.freezes), (4, 0), "the freeze covers a quiet week");
        p.roll_over(monday + 42);
        assert_eq!(p.streak, 0);
        let snap = p.clone();
        p.roll_over(monday + 42);
        assert_eq!(p, snap);
    }

    #[test]
    fn levels_rise_and_challenges_need_no_putts() {
        assert_eq!(level_of(0), 1);
        for l in 1..60 {
            assert_eq!(level_of(xp_for(l)), l);
            assert!(xp_for(l + 1) > xp_for(l));
        }
        for w in 2900..3100 {
            assert_eq!(challenges(w), challenges(w));
            assert!(challenges(w).iter().all(|c| !c.metric.needs_putting()));
        }
    }

    #[test]
    fn rounds_set_records() {
        let r = HoleResult { par: 4, score: 3, putts: 1, penalties: 0, gir: true, fairway: Some(true), putting: Putting::None };
        let f = Fact::Round {
            card: Card { holes: vec![r; 18] },
            golfer: "a".into(),
            wind: 2.0,
            holes_on_course: 18,
            by_hole: Some(vec![3; 18]),
            at: scene(),
        };
        let mut p = Progress::default();
        p.apply(at(0, 9), &f, &[]);
        assert_eq!(p.bests.screen.courses["c"].round["none"], 54);
        assert_eq!(p.value(Metric::BogeyFreeRounds), 1.0);
        assert!(p.golfer_level("a") >= 1);
    }

    #[test]
    fn feats_come_once_and_all_together() {
        let mut p = Progress::default();
        let first = p.apply(at(0, 9), &shot(), &[]);
        assert!(!first.feats.is_empty() && first.feats.iter().all(|f| f.kind == Kind::First));
        let mut far = shot();
        if let Fact::Shot { shot, .. } = &mut far {
            (shot.total, shot.carry) = (240.0, 221.0);
        }
        let g = p.apply(at(1, 9), &far, &[]);
        assert_eq!(g.feats.iter().filter(|f| f.kind == Kind::Beat).count(), 3, "drive, drive on the hole and carry");
        assert!(p.apply(at(1, 9), &far, &[]).feats.is_empty(), "never twice");
        let mut all = first.clone();
        all.merge(g);
        assert_eq!(all.feats.len(), 3);
    }

    #[test]
    fn records_of_the_first_version_move() {
        let mut p: Progress = serde_json::from_str(
            r#"{"xp":5,"records":{"longest_drive":251.5,"longest_hole_out":0.0,"closest_pin":1.2,"fastest_ball":66.0,"best_rounds":{"c":-3}}}"#,
        )
        .unwrap();
        p.move_records();
        let b = &p.bests.screen;
        assert_eq!((b.drive, b.hole_out, b.pin, b.ball_speed), (Some(251.5), None, Some(1.2), Some(66.0)));
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("longest_drive") && p.records.is_none());
    }

    #[test]
    fn survives_a_json_round_trip() {
        let mut p = Progress::default();
        p.apply(at(0, 9), &shot(), &list());
        let s = serde_json::to_string(&Pairs::from(&p)).unwrap();
        assert!(!s.is_empty());
    }

    #[derive(Serialize)]
    struct Pairs<'a>(Vec<(&'a Metric, &'a f64)>);
    impl<'a> From<&'a Progress> for Pairs<'a> {
        fn from(p: &'a Progress) -> Self {
            Self(p.counts.iter().collect())
        }
    }
}
