// SPDX-License-Identifier: Apache-2.0
//! Four small games on the range: rings, the longest drive, closest to the pin, and boats to sink.

use crate::Rng;
use alloc::{vec, vec::Vec};
use core::f64::consts::FRAC_PI_2;
use glam::DVec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sport {
    #[default]
    Rings,
    Drive,
    Pin,
    Boats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grade {
    #[default]
    Easy,
    Medium,
    Hard,
}

impl Sport {
    pub const ALL: [Sport; 4] = [Sport::Rings, Sport::Boats, Sport::Pin, Sport::Drive];

    pub fn label(self) -> &'static str {
        match self {
            Sport::Rings => "Rings",
            Sport::Drive => "Longest drive",
            Sport::Pin => "Closest to the pin",
            Sport::Boats => "Sink the boats",
        }
    }
    pub fn note(self) -> &'static str {
        match self {
            Sport::Rings => "Ten balls. Another ring for each: the nearer to its middle, the more points.",
            Sport::Drive => "Five balls. The longest one that stops on the painted fairway counts.",
            Sport::Pin => "Five balls at one flag. The nearest one counts.",
            Sport::Boats => "Hit as many boats as you can before the time is up.",
        }
    }
    /// How many balls everybody has. None where the time ends it.
    pub fn balls(self) -> Option<usize> {
        match self {
            Sport::Rings => Some(10),
            Sport::Drive | Sport::Pin => Some(5),
            Sport::Boats => None,
        }
    }
    /// Whether `a` is a better result than `b`.
    pub fn better(self, a: f64, b: f64) -> bool {
        if self == Sport::Pin { a < b } else { a > b }
    }
}

impl Grade {
    pub const ALL: [Grade; 3] = [Grade::Easy, Grade::Medium, Grade::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Grade::Easy => "Easy",
            Grade::Medium => "Medium",
            Grade::Hard => "Hard",
        }
    }
    fn of<T>(self, easy: T, medium: T, hard: T) -> T {
        match self {
            Grade::Easy => easy,
            Grade::Medium => medium,
            Grade::Hard => hard,
        }
    }
    /// Metres from the tee between which the rings lie.
    pub fn rings(self) -> (f64, f64) {
        self.of((45.0, 110.0), (55.0, 160.0), (60.0, 220.0))
    }
    /// Width of the painted fairway, metres.
    pub fn lane(self) -> f64 {
        self.of(60.0, 40.0, 25.0)
    }
    /// Which flag of the range, and how far away it is, in yards.
    pub fn flag(self) -> (usize, u32) {
        self.of((1, 75), (3, 125), (5, 200))
    }
    /// So close to its middle a ball sinks a boat, metres.
    pub fn hull(self) -> f64 {
        self.of(14.0, 10.0, 7.0)
    }
    /// How fast boats go, m/s.
    pub fn speed(self) -> f64 {
        self.of(0.0, 1.0, 2.0)
    }
    /// Metres from the ball between which boats lie.
    pub fn boats(self) -> (f64, f64) {
        self.of((50.0, 100.0), (60.0, 140.0), (70.0, 180.0))
    }
}

/// Rings painted on the ground, the smallest first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rings {
    pub mid: DVec2,
    pub radii: [f64; 3],
}

/// What the three rings are worth.
pub const POINTS: [u32; 3] = [50, 25, 10];

impl Rings {
    /// So far from the tee, a little to the right or left of straight on.
    pub fn at(far: f64, turn: f64, grade: Grade) -> Self {
        let share = grade.of([0.06, 0.12, 0.20], [0.045, 0.09, 0.15], [0.03, 0.06, 0.10]);
        // Close by they would be too small to be seen.
        let least = [3.0, 6.0, 10.0];
        let radii = core::array::from_fn(|i| (far * share[i]).max(least[i] * grade.of(1.0, 0.75, 0.5)));
        Rings { mid: DVec2::new(libm::sin(turn), -libm::cos(turn)) * far, radii }
    }
    /// Points of a ball that came down at one place and stopped at another: the better one counts.
    pub fn points(&self, land: DVec2, end: DVec2) -> u32 {
        let near = land.distance(self.mid).min(end.distance(self.mid));
        self.radii.iter().zip(POINTS).find(|(r, _)| near <= **r).map_or(0, |(_, p)| p)
    }
}

/// A fairway painted on the range, straight on from the tee.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub wide: f64,
    pub from: f64,
    pub to: f64,
}

impl Lane {
    pub fn new(wide: f64) -> Self {
        Lane { wide, from: 60.0, to: 330.0 }
    }
    /// A ball that stops on it, or runs out at its far end.
    pub fn holds(&self, p: DVec2) -> bool {
        p.x.abs() <= self.wide / 2.0 && -p.y >= self.from
    }
}

/// From where boats are played: the ledge low by the sea, at the side of the range.
pub const SHORE: DVec2 = DVec2::new(-88.0, -165.0);
/// So many boats are out there at once.
pub const FLEET: usize = 3;
/// Seconds until another one takes the place of a boat that was hit.
const NEXT: f64 = 2.5;
/// How far it is to go under, for the eye.
pub const SINKS: f64 = 2.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boat {
    /// Counts all boats of the game: which way it goes follows from it.
    pub number: u32,
    /// When it was hit.
    pub sunk: Option<f64>,
}

/// One ball of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Try {
    /// Points in a ring, or boats.
    pub points: u32,
    /// How long, or how far from the flag. None for a ball that does not count.
    pub metres: Option<f64>,
}

/// What one player has done.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub balls: Vec<Try>,
    /// Seconds that are left for boats, and whether they run.
    pub left: f64,
    pub begun: bool,
    /// Real balls had help from the game.
    pub helped: bool,
    pub real: bool,
    /// It was their best one ever.
    pub best: bool,
}

/// A game that is played.
#[derive(Clone, Debug, PartialEq)]
pub struct Contest {
    pub sport: Sport,
    pub grade: Grade,
    pub seed: u64,
    /// Distances are whole numbers of this many metres.
    pub step: f64,
    pub sheets: Vec<Sheet>,
    /// Seconds that boats have sailed, and those that are out there.
    pub time: f64,
    pub fleet: Vec<Boat>,
    launched: u32,
}

/// Seconds for boats: on the screen, and with real balls, which have to be teed up.
pub const TIME: [f64; 2] = [90.0, 180.0];

impl Contest {
    /// `real` says who hits real balls.
    pub fn new(sport: Sport, grade: Grade, real: &[bool], seed: u64, step: f64) -> Self {
        let sheet =
            |r: &bool| Sheet { balls: vec![], left: TIME[*r as usize], begun: false, helped: false, real: *r, best: false };
        let sheets = real.iter().map(sheet).collect();
        let mut c = Contest { sport, grade, seed, step, sheets, time: 0.0, fleet: vec![], launched: 0 };
        c.sail();
        c
    }
    /// New boats, for whoever comes next.
    pub fn sail(&mut self) {
        // The same ones for everybody.
        (self.time, self.launched) = (0.0, FLEET as u32);
        self.fleet = (0..FLEET as u32).map(|number| Boat { number, sunk: None }).collect();
    }
    fn done(&self, player: usize) -> bool {
        let s = &self.sheets[player];
        self.sport.balls().map_or(s.left <= 0.0, |n| s.balls.len() >= n)
    }
    /// Who plays now. With boats everybody has all of their time at once, else it goes round ball by ball.
    pub fn turn(&self) -> Option<usize> {
        let left = (0..self.sheets.len()).filter(|i| !self.done(*i));
        if self.sport == Sport::Boats { left.min() } else { left.min_by_key(|i| self.sheets[*i].balls.len()) }
    }
    /// The rings for a ball, counted from 0: the same ones for everybody.
    pub fn rings(&self, ball: usize) -> Rings {
        let mut r = Rng::new(self.seed).fork(ball as u64 + 31);
        let (near, far) = self.grade.rings();
        // Not the same distance twice in a row: the ten lie in ten parts of the way, mixed up.
        let mut order: [usize; 10] = core::array::from_fn(|i| i);
        let mut mix = Rng::new(self.seed).fork(7);
        (1..10).rev().for_each(|i| order.swap(i, mix.below(i + 1)));
        let part = (order[ball % 10] as f64 + r.unit()) / 10.0;
        let far = libm::round((near + (far - near) * part) / self.step) * self.step;
        Rings::at(far, r.range(-0.08, 0.08), self.grade)
    }
    pub fn lane(&self) -> Lane {
        Lane::new(self.grade.lane())
    }
    /// Where a boat is now and which way it goes, on the ground from above.
    pub fn boat(&self, b: Boat) -> (DVec2, DVec2) {
        let slot = b.number as usize % FLEET;
        let mut r = Rng::new(self.seed).fork(b.number as u64 + 500);
        let (near, far) = self.grade.boats();
        // Each in a part of the sea of its own, and one of them always close by.
        let depth = (b.number as usize + b.number as usize / FLEET) % FLEET;
        let far = near + (far - near) * (depth as f64 + r.unit()) / FLEET as f64;
        let turn = (slot as f64 - 1.0) * 0.36 + r.range(-0.06, 0.06);
        // Straight on is the sea.
        let out = DVec2::new(-libm::cos(turn), libm::sin(turn));
        let along = out.perp();
        let (reach, speed) = ((far * 0.12).min(14.0), self.grade.speed());
        // To and fro, at an even pace.
        let way = if b.sunk.is_some() { b.sunk.unwrap_or_default() } else { self.time } * speed + r.range(0.0, 4.0 * reach);
        let q = way % (4.0 * reach);
        let (x, back) = if q < 2.0 * reach { (q - reach, 1.0) } else { (3.0 * reach - q, -1.0) };
        (SHORE + out * far + along * x, along * back)
    }
    /// Boats that can be hit.
    pub fn afloat(&self) -> impl Iterator<Item = Boat> + '_ {
        self.fleet.iter().copied().filter(|b| b.sunk.is_none())
    }
    /// The time goes on for the boats: those that were hit make room for others.
    pub fn pass(&mut self, seconds: f64) {
        self.time += seconds;
        for i in 0..self.fleet.len() {
            if self.fleet[i].sunk.is_some_and(|t| self.time > t + SINKS + NEXT) {
                // The next number with the same place in the fleet.
                let mut n = self.launched;
                while n as usize % FLEET != self.fleet[i].number as usize % FLEET {
                    n += 1;
                }
                self.launched = n + 1;
                self.fleet[i] = Boat { number: n, sunk: None };
            }
        }
    }
    /// A ball comes down at sea. The number of the boat that it hits.
    pub fn splash(&mut self, at: DVec2) -> Option<u32> {
        let near = |b: Boat| self.boat(b).0.distance(at);
        let hit = self.afloat().map(|b| (b.number, near(b))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        if hit.1 > self.grade.hull() {
            return None;
        }
        let now = self.time;
        self.fleet.iter_mut().filter(|b| b.number == hit.0).for_each(|b| b.sunk = Some(now));
        Some(hit.0)
    }
    /// What the balls of a player are worth so far. None while nothing counts.
    pub fn score(&self, player: usize) -> Option<f64> {
        let balls = self.sheets[player].balls.iter();
        match self.sport {
            Sport::Rings | Sport::Boats => Some(balls.map(|b| b.points).sum::<u32>() as f64),
            _ => balls.filter_map(|b| b.metres).reduce(|a, b| if self.sport.better(b, a) { b } else { a }),
        }
    }
    /// Everybody, the best first, each with their place. Those who are level share it.
    pub fn places(&self) -> Vec<(usize, usize)> {
        let ahead = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => self.sport.better(a, b),
            (a, b) => a.is_some() && b.is_none(),
        };
        let place = |i: usize| 1 + (0..self.sheets.len()).filter(|k| ahead(self.score(*k), self.score(i))).count();
        let mut all: Vec<_> = (0..self.sheets.len()).map(|i| (i, place(i))).collect();
        all.sort_by_key(|p| p.1);
        all
    }
}

/// The best somebody has done in one game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Best {
    pub sport: Sport,
    pub grade: Grade,
    /// With real balls.
    pub real: bool,
    pub score: f64,
}

/// The best of all games.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bests(pub Vec<Best>);

impl Bests {
    pub fn of(&self, sport: Sport, grade: Grade, real: bool) -> Option<f64> {
        self.0.iter().find(|b| (b.sport, b.grade, b.real) == (sport, grade, real)).map(|b| b.score)
    }
    /// Whether this is the best so far. Then it is kept.
    pub fn add(&mut self, new: Best) -> bool {
        let old = self.0.iter().position(|b| (b.sport, b.grade, b.real) == (new.sport, new.grade, new.real));
        match old {
            // No points and no boat are nothing to keep.
            _ if new.sport != Sport::Pin && new.score <= 0.0 => return false,
            Some(i) if !new.sport.better(new.score, self.0[i].score) => return false,
            Some(i) => self.0[i] = new,
            None => self.0.push(new),
        }
        true
    }
}

/// The way from the shore out to the middle of the sea, as a heading: 0 is straight on from the tee.
pub const OUT: f64 = -FRAC_PI_2;

#[cfg(test)]
mod tests {
    use super::*;

    fn game(sport: Sport, grade: Grade, players: usize) -> Contest {
        Contest::new(sport, grade, &vec![false; players], 5, 5.0)
    }
    fn ball(points: u32, metres: Option<f64>) -> Try {
        Try { points, metres }
    }

    #[test]
    fn everybody_has_the_same_number_of_balls_and_then_it_is_over() {
        for sport in [Sport::Rings, Sport::Drive, Sport::Pin] {
            let mut c = game(sport, Grade::Easy, 3);
            let mut seen = vec![];
            while let Some(i) = c.turn() {
                seen.push(i);
                c.sheets[i].balls.push(ball(0, None));
            }
            assert_eq!(seen.len(), 3 * sport.balls().unwrap());
            assert!(seen.iter().enumerate().all(|(n, i)| n % 3 == *i), "{seen:?}");
        }
        // With boats one after the other has the whole time.
        let mut c = game(Sport::Boats, Grade::Easy, 2);
        c.sheets[0].balls.extend([ball(1, None); 9]);
        assert_eq!(c.turn(), Some(0));
        c.sheets[0].left = 0.0;
        assert_eq!(c.turn(), Some(1));
        c.sheets[1].left = -0.1;
        assert_eq!(c.turn(), None);
    }

    #[test]
    fn the_rings_are_somewhere_else_for_each_ball_and_alike_for_all() {
        for grade in Grade::ALL {
            let c = game(Sport::Rings, grade, 2);
            let far: Vec<f64> = (0..10).map(|i| c.rings(i).mid.length()).collect();
            let (near, long) = grade.rings();
            for (i, f) in far.iter().enumerate() {
                assert!(*f > near - 3.0 && *f < long + 3.0 && (f / 5.0 - libm::round(f / 5.0)).abs() < 1e-9, "{f}");
                assert_eq!(c.rings(i), game(Sport::Rings, grade, 4).rings(i));
                let r = c.rings(i).radii;
                assert!(r[0] < r[1] && r[1] < r[2]);
            }
            let (least, most) = far.iter().fold((1e9f64, 0.0f64), |a, f| (a.0.min(*f), a.1.max(*f)));
            assert!(most - least > 0.7 * (long - near), "{grade:?} {far:?}");
        }
    }

    #[test]
    fn the_better_of_landing_and_stopping_counts_in_the_rings() {
        let r = Rings::at(100.0, 0.0, Grade::Easy);
        let at = |far: f64| DVec2::new(0.0, -far);
        assert_eq!(r.points(at(100.0), at(100.0)), 50);
        assert_eq!(r.points(at(98.0), at(130.0)), 50);
        assert_eq!(r.points(at(85.0), at(108.0)), 25);
        assert_eq!(r.points(at(70.0), at(82.0)), 10);
        assert_eq!(r.points(at(70.0), at(75.0)), 0);
    }

    #[test]
    fn only_what_stops_on_the_painted_fairway_is_a_drive() {
        let l = Lane::new(40.0);
        assert!(l.holds(DVec2::new(19.0, -230.0)) && !l.holds(DVec2::new(21.0, -230.0)));
        assert!(!l.holds(DVec2::new(0.0, -20.0)), "a topped ball is none");
        assert!(l.holds(DVec2::new(0.0, -340.0)), "nobody is too long");
    }

    #[test]
    fn the_longest_drive_and_the_nearest_ball_count() {
        let mut c = game(Sport::Drive, Grade::Hard, 3);
        c.sheets[0].balls = vec![ball(0, Some(200.0)), ball(0, None), ball(0, Some(231.0))];
        c.sheets[2].balls = vec![ball(0, Some(240.0))];
        assert_eq!((c.score(0), c.score(1), c.score(2)), (Some(231.0), None, Some(240.0)));
        assert_eq!(c.places(), [(2, 1), (0, 2), (1, 3)]);
        c.sport = Sport::Pin;
        assert_eq!(c.score(0), Some(200.0));
        assert_eq!(c.places(), [(0, 1), (2, 2), (1, 3)]);
        c.sheets[2].balls[0].metres = Some(200.0);
        assert_eq!(c.places(), [(0, 1), (2, 1), (1, 3)], "level");
    }

    #[test]
    fn a_boat_is_hit_where_it_is_and_another_one_comes() {
        for grade in Grade::ALL {
            let mut c = game(Sport::Boats, grade, 1);
            for n in 0..200 {
                c.pass(0.5);
                let Some(b) = c.afloat().next() else { continue };
                let (at, way) = c.boat(b);
                let far = at.distance(SHORE);
                assert!(far > grade.boats().0 - 1.0 && far < grade.boats().1 + 3.0, "{far}");
                assert!(way.dot(at - SHORE).abs() < far * 0.5);
                assert_eq!(c.splash(SHORE), None);
                // Not into two of them at once.
                assert!(c.afloat().all(|o| o == b || c.boat(o).0.distance(at) > grade.hull()), "{n}");
                assert_eq!(c.splash(at + DVec2::X * (grade.hull() - 0.5)), Some(b.number));
                assert!(c.afloat().all(|o| o != b));
                c.pass(SINKS + NEXT + 0.1);
                assert_eq!(c.afloat().count(), FLEET);
                let mut all: Vec<_> = c.fleet.iter().map(|b| b.number % FLEET as u32).collect();
                all.sort();
                assert_eq!(all, [0, 1, 2]);
            }
            c.sail();
            assert_eq!(c.fleet, game(Sport::Boats, grade, 1).fleet);
        }
    }

    #[test]
    fn boats_go_as_fast_as_they_should() {
        for grade in Grade::ALL {
            let mut c = game(Sport::Boats, grade, 1);
            let b = c.fleet[1];
            for _ in 0..400 {
                let was = c.boat(b).0;
                c.pass(0.1);
                assert!(c.boat(b).0.distance(was) <= grade.speed() * 0.1 + 1e-9);
            }
        }
    }

    #[test]
    fn only_something_better_is_kept_and_each_kind_for_itself() {
        let mut b = Bests::default();
        let of = |sport, real, score| Best { sport, grade: Grade::Easy, real, score };
        assert!(!b.add(of(Sport::Rings, false, 0.0)));
        assert!(b.add(of(Sport::Rings, false, 120.0)) && !b.add(of(Sport::Rings, false, 120.0)));
        assert!(b.add(of(Sport::Rings, true, 90.0)) && b.add(of(Sport::Rings, false, 135.0)));
        assert!(b.add(of(Sport::Pin, true, 4.0)) && !b.add(of(Sport::Pin, true, 5.0)) && b.add(of(Sport::Pin, true, 0.2)));
        assert_eq!((b.of(Sport::Rings, Grade::Easy, false), b.of(Sport::Rings, Grade::Easy, true)), (Some(135.0), Some(90.0)));
        assert_eq!((b.of(Sport::Pin, Grade::Easy, true), b.of(Sport::Pin, Grade::Hard, true)), (Some(0.2), None));
    }
}
