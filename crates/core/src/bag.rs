// SPDX-License-Identifier: Apache-2.0
//! What somebody's own clubs do: how far each one goes, what lies between two of them, how steady it is, and how that
//! changed over weeks and months. Everything here comes from shots that were hit, and none of it changes a shot.

use crate::{
    Air, Club, Launch, Value,
    flight::yardage,
    likely::USUAL_PACE,
    progress::{ClubShot, Day, week_of},
    range::ENOUGH,
    shots::RealShot,
    units::MPH,
};
use alloc::{collections::BTreeMap, vec::Vec};
use serde::{Deserialize, Serialize};

/// The clubs that go through the air.
pub const CLUBS: usize = Club::Putter as usize;
/// The distance of a club comes from so many of its last balls.
pub const LATEST: usize = 20;
/// So many full balls tell the caddie how far a club goes: of five that were hit two may go wrong.
pub const FULL: usize = 3;
/// From so many balls on the steadiness of a club may be a best mark.
pub const MARK: usize = 10;
/// Clubs closer to each other than this do the same, metres: five yards.
pub const CLOSE: f64 = 4.572;
/// Sets of clubs a player can choose from.
pub const SETS: usize = 3;

/// The clubs that are left out, in three sets to choose from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sets {
    pub now: usize,
    pub out: [Vec<Club>; SETS],
}

impl Sets {
    pub fn left_out(&self) -> [bool; CLUBS] {
        let out = &self.out[self.now % SETS];
        let all = core::array::from_fn(|i| out.contains(&Club::ALL[i]));
        // Nobody plays without a club.
        if all == [true; CLUBS] { [false; CLUBS] } else { all }
    }
    pub fn carries(&self, c: Club) -> bool {
        self.left_out().get(c as usize).is_none_or(|o| !o)
    }
    pub fn clubs(&self) -> impl Iterator<Item = Club> + use<> {
        let out = self.left_out();
        Club::ALL.into_iter().take(CLUBS).filter(move |c| !out[*c as usize])
    }
    /// In or out. The last one stays.
    pub fn turn(&mut self, c: Club) {
        if c == Club::Putter || self.carries(c) && self.clubs().count() < 2 {
            return;
        }
        let out = &mut self.out[self.now % SETS];
        match out.iter().position(|o| *o == c) {
            Some(i) => _ = out.remove(i),
            None => out.push(c),
        }
    }
}

/// One club as somebody hits it, from its last full balls. Metres, to the right is positive, `off` are standard deviations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub balls: usize,
    /// In still air at sea level where the numbers of the ball are known, else as the balls flew.
    pub carry: f64,
    pub carry_off: f64,
    pub offline: f64,
    pub offline_off: f64,
    /// How such a ball starts, straight and on line.
    pub launch: Option<Launch>,
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

fn spread(v: &[f64]) -> (f64, f64) {
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let less = (v.len() as f64 - 1.0).max(1.0);
    (mean, libm::sqrt(v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / less))
}

/// The balls of a full swing: chips, half swings and tops tell nothing about the distance of a club.
fn full<'a>(shots: &[&'a ClubShot]) -> Vec<&'a ClubShot> {
    let part = |f: &dyn Fn(&ClubShot) -> Option<f64>, share: f64| {
        let mut all: Vec<f64> = shots.iter().filter_map(|s| f(s)).collect();
        all.sort_by(f64::total_cmp);
        all.get(all.len().saturating_sub(1) * 3 / 4).map_or(0.0, |good| good * share)
    };
    let speed = |s: &ClubShot| s.get(Value::BallSpeed).map(|x| x.0);
    let (fast, far) = (part(&speed, 0.85), part(&|s| Some(s.carry as f64), 0.65));
    shots.iter().copied().filter(|s| speed(s).is_none_or(|v| v >= fast) && s.carry as f64 >= far.max(1.0)).collect()
}

impl Own {
    /// From these balls, the last ones last. None without a full one.
    pub fn of<'a>(shots: impl Iterator<Item = &'a ClubShot>) -> Option<Self> {
        let all = full(&shots.collect::<Vec<_>>());
        if all.is_empty() {
            return None;
        }
        let of = |f: fn(&ClubShot) -> f64| all.iter().map(|s| f(s)).collect::<Vec<f64>>();
        let (far, side) = (of(|s| s.carry as f64), of(|s| s.offline as f64));
        let known = |v: Value| -> Option<f64> {
            let x: Vec<f64> = all.iter().filter_map(|s| s.get(v).map(|x| x.0)).collect();
            (x.len() * 2 > all.len()).then(|| middle(x))
        };
        let launch = match (known(Value::BallSpeed), known(Value::Launch), known(Value::Spin)) {
            (Some(speed), Some(angle), Some(spin)) => Some(Launch { speed, angle, spin, ..Launch::default() }),
            _ => None,
        };
        let launch = launch.filter(Launch::plausible);
        let carry = launch.map_or_else(|| middle(far.clone()), |l| yardage(l, Air::default()).0);
        let ((_, carry_off), (offline, offline_off)) = (spread(&far), spread(&side));
        Some(Self { balls: all.len(), carry, carry_off, offline, offline_off, launch })
    }

    /// From 0 to 100, where every ball on the same spot is 100.
    pub fn steady(&self) -> Option<u8> {
        let off = libm::hypot(self.carry_off, self.offline_off) / self.carry.max(1.0);
        (self.balls >= ENOUGH).then(|| libm::round(100.0 * libm::exp(-5.0 * off)) as u8)
    }
}

/// The last balls of a club, with real clubs or on the screen.
pub fn latest(shots: &[ClubShot], real: bool) -> impl Iterator<Item = &ClubShot> {
    parts(shots, real).1
}

/// The balls before the last ones, as far as they are kept.
pub fn earlier(shots: &[ClubShot], real: bool) -> impl Iterator<Item = &ClubShot> {
    parts(shots, real).0
}

fn parts(shots: &[ClubShot], real: bool) -> (impl Iterator<Item = &ClubShot>, impl Iterator<Item = &ClubShot>) {
    let all = move || shots.iter().filter(move |s| s.real == real);
    let old = all().count().saturating_sub(LATEST);
    (all().take(old), all().skip(old))
}

/// What the caddie goes by for somebody who hits real balls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    /// Usual ball speed as a share of a tour player's.
    pub pace: f64,
    /// The usual start of a ball, for each club that was hit often enough.
    pub own: [Option<Launch>; CLUBS],
    pub out: [bool; CLUBS],
}

impl Default for Habits {
    fn default() -> Self {
        Self { pace: USUAL_PACE, own: [None; CLUBS], out: [false; CLUBS] }
    }
}

impl Habits {
    pub fn of(pace: Option<f64>, trends: &BTreeMap<Club, Vec<ClubShot>>, sets: &Sets) -> Self {
        let own = core::array::from_fn(|i| {
            let own = Own::of(latest(trends.get(&Club::ALL[i])?, true))?;
            own.launch.filter(|_| own.balls >= FULL)
        });
        Self { pace: pace.unwrap_or(USUAL_PACE), own, out: sets.left_out() }
    }

    fn share(&self, i: usize) -> Option<f64> {
        self.own[i].map(|l| l.speed / (Club::ALL[i].spec().speed * MPH))
    }

    /// Ball speed with a club as a share of a tour player's. One that was not hit goes by its neighbours, for who is slow
    /// with the 7 iron is slow with the 8 iron.
    pub fn pace_with(&self, c: Club) -> f64 {
        let at = (c as usize).min(CLUBS - 1);
        let near = |mut all: &mut dyn Iterator<Item = usize>| (&mut all).find_map(|i| Some((i, self.share(i)?)));
        match (near(&mut (0..=at).rev()), near(&mut (at..CLUBS))) {
            (Some((a, x)), Some((b, y))) if a != b => x + (y - x) * (at - a) as f64 / (b - a) as f64,
            (Some((_, x)), _) | (_, Some((_, x))) => x,
            _ => self.pace,
        }
    }

    /// The ball to expect from a share of a full swing.
    pub fn launch(&self, c: Club, power: f64) -> Launch {
        let share = self.pace_with(c);
        let l = c.usual(power * share);
        match self.own.get(c as usize).copied().flatten() {
            Some(o) => {
                let usual = c.usual(share);
                Launch { angle: l.angle + o.angle - usual.angle, spin: l.spin * o.spin / usual.spin, ..l }
            }
            None => l,
        }
    }

    /// Close enough to go on with what was worked out before.
    pub fn like(&self, o: &Self) -> bool {
        let same = |c: &Club| {
            let (a, b) = (self.launch(*c, 1.0), o.launch(*c, 1.0));
            (a.speed / b.speed - 1.0).abs() < 0.015 && (a.angle - b.angle).abs() < 0.7 && (a.spin / b.spin - 1.0).abs() < 0.07
        };
        self.out == o.out && Club::ALL[..CLUBS].iter().all(same)
    }
}

/// What lies between a club and the next shorter one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    /// Both go equally far, or the shorter one goes farther.
    Same,
    Fine,
    /// No club for what lies between them.
    Hole,
}

pub fn between(longer: f64, shorter: f64) -> Between {
    match longer - shorter {
        d if d < CLOSE => Between::Same,
        // The longer the clubs, the more may lie between them.
        d if d > (longer * 0.14).max(4.0 * CLOSE) => Between::Hole,
        _ => Between::Fine,
    }
}

/// A week or a month of one club.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The first day of it.
    pub from: Day,
    pub own: Own,
}

/// The day on which its month began.
pub fn month_of(day: Day) -> Day {
    let (y, m) = calendar(day);
    // Back over the days of this month, 31 at most.
    (1..31).map(|n| day - n).find(|d| calendar(*d) != (y, m)).map_or(day - 30, |d| d + 1)
}

/// Year and month from 1.
pub fn calendar(day: Day) -> (i32, u32) {
    // Counted from the first of March of the year 0, so that the odd day comes last.
    let z = day as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let d = z.rem_euclid(146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let m = (5 * (d - (365 * y + y / 4 - y / 100)) + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    ((y + era * 400 + (month <= 2) as i64) as i32, month as u32)
}

/// Weeks, or months once there is more than a season of it, the oldest first. Only shots whose club is known count.
pub fn over_time<'a>(shots: impl Iterator<Item = &'a RealShot>, zone: i64) -> BTreeMap<Club, Vec<Span>> {
    const SEASON: i32 = 13;
    let mut clubs: BTreeMap<Club, Vec<ClubShot>> = BTreeMap::new();
    for s in shots.filter(|s| !s.out && s.known != crate::shots::Known::Guess && s.club != Club::Putter) {
        clubs.entry(s.club).or_default().extend(s.club_shot(zone));
    }
    let days = || clubs.values().flatten().map(|s| s.day);
    let weeks = days().max().map_or(0, week_of) - days().min().map_or(0, week_of) < SEASON;
    let start = |d: Day| if weeks { d - crate::progress::weekday(d) as Day } else { month_of(d) };
    let spans = |all: &Vec<ClubShot>| {
        let mut by: BTreeMap<Day, Vec<&ClubShot>> = BTreeMap::new();
        for s in all {
            by.entry(start(s.day)).or_default().push(s);
        }
        by.into_iter().filter_map(|(from, s)| Some(Span { from, own: Own::of(s.into_iter())? })).collect::<Vec<_>>()
    };
    clubs.iter().map(|(c, all)| (*c, spans(all))).filter(|x| !x.1.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Measured, Rng, units::YARD};
    use alloc::vec;

    /// A ball as a monitor sees it, so much faster or slower than usual.
    fn ball(c: Club, share: f64, day: Day) -> ClubShot {
        let l = c.usual(share);
        let mut all = Measured::default();
        for (v, x) in [(Value::BallSpeed, l.speed), (Value::Launch, l.angle), (Value::Spin, l.spin)] {
            all.set(v, x);
        }
        ClubShot { day, carry: yardage(l, Air::default()).0 as f32, offline: 0.0, good: true, real: true, all }
    }

    fn bag(clubs: &[(Club, f64)], balls: usize) -> BTreeMap<Club, Vec<ClubShot>> {
        clubs.iter().map(|(c, share)| (*c, (0..balls).map(|_| ball(*c, *share, 9)).collect())).collect()
    }

    #[test]
    fn a_club_goes_as_far_as_its_full_balls() {
        let mut rng = Rng::new(3);
        let mut all: Vec<_> = (0..14).map(|_| ball(Club::Iron7, 0.8 + 0.02 * rng.normal(), 9)).collect();
        let clean = Own::of(all.iter()).unwrap();
        let far = yardage(Club::Iron7.usual(0.8), Air::default()).0;
        assert!((clean.carry - far).abs() < 3.0 && clean.balls >= 12, "{clean:?} for {far}");
        // Chips and a topped ball say nothing about how far it goes.
        all.extend([0.2, 0.3, 0.45].map(|s| ball(Club::Iron7, s, 9)));
        all.push(ClubShot { carry: 11.0, ..ball(Club::Iron7, 0.8, 9) });
        let own = Own::of(all.iter()).unwrap();
        assert!((own.carry - clean.carry).abs() < 1.5 && own.balls <= 14, "{own:?}");
        assert!(Own::of([].iter()).is_none());
    }

    #[test]
    fn a_club_without_numbers_of_the_ball_has_its_carry() {
        let all: Vec<_> = [100.0, 104.0, 102.0, 30.0]
            .map(|carry| ClubShot { day: 1, carry, offline: 3.0, good: true, real: false, all: Measured::default() })
            .into();
        let own = Own::of(all.iter()).unwrap();
        assert_eq!((own.balls, own.carry, own.offline, own.launch), (3, 102.0, 3.0, None));
    }

    #[test]
    fn steady_is_measured_against_the_distance() {
        let own = |carry: f64, off: f64| Own { balls: 9, carry, carry_off: off, offline: 20.0, offline_off: off, launch: None };
        assert_eq!(own(150.0, 0.0).steady(), Some(100));
        let (close, wide) = (own(150.0, 5.0).steady().unwrap(), own(150.0, 15.0).steady().unwrap());
        assert!(close > 70 && wide < 60 && wide > 30, "{close} {wide}");
        assert!(own(80.0, 5.0).steady().unwrap() < close, "five metres are more with a wedge");
        assert_eq!(Own { balls: 4, ..own(150.0, 1.0) }.steady(), None);
    }

    #[test]
    fn clubs_that_were_not_hit_go_by_their_neighbours() {
        let trends = bag(&[(Club::Iron5, 0.7), (Club::Iron9, 0.9)], FULL);
        let h = Habits::of(Some(0.5), &trends, &Sets::default());
        for (c, share) in [(Club::Driver, 0.7), (Club::Iron5, 0.7), (Club::Iron7, 0.8), (Club::Iron9, 0.9), (Club::Lob, 0.9)] {
            assert!((h.pace_with(c) - share).abs() < 1e-3, "{c:?} {}", h.pace_with(c));
        }
        // Too few balls, or swings on the screen, and only the pace is known.
        let few = Habits::of(Some(0.5), &bag(&[(Club::Iron5, 0.7)], FULL - 1), &Sets::default());
        assert_eq!(few, Habits { pace: 0.5, ..Habits::default() });
        let mut screen = bag(&[(Club::Iron5, 0.7)], 20);
        screen.values_mut().flatten().for_each(|s| s.real = false);
        assert_eq!(Habits::of(None, &screen, &Sets::default()), Habits::default());
        assert_eq!(few.launch(Club::Iron8, 1.0), Club::Iron8.usual(0.5));
    }

    #[test]
    fn the_caddie_expects_the_ball_that_is_usual_for_this_player() {
        let own = Launch { speed: 50.0, angle: 21.0, spin: 5200.0, ..Launch::default() };
        let mut h = Habits::default();
        h.own[Club::Iron7 as usize] = Some(own);
        let l = h.launch(Club::Iron7, 1.0);
        assert!((l.speed - own.speed).abs() < 1e-9 && (l.angle - own.angle).abs() < 1e-9 && (l.spin - own.spin).abs() < 1e-6);
        let half = h.launch(Club::Iron7, 0.5);
        assert!((half.speed - 25.0).abs() < 1e-9 && half.spin < l.spin && half.angle >= l.angle);
        let mut near = h;
        assert!(h.like(&near));
        near.own[Club::Iron7 as usize] = Some(Launch { speed: 52.0, ..own });
        assert!(
            !h.like(&near) && !h.like(&Habits { out: Sets { now: 0, out: [vec![Club::Gap], vec![], vec![]] }.left_out(), ..h })
        );
    }

    #[test]
    fn a_club_can_stay_at_home_and_one_is_always_there() {
        let mut s = Sets::default();
        assert_eq!(s.clubs().count(), CLUBS);
        s.turn(Club::Hybrid4);
        s.turn(Club::Putter);
        assert!(!s.carries(Club::Hybrid4) && s.carries(Club::Putter) && s.clubs().count() == CLUBS - 1);
        s.now = 1;
        assert!(s.carries(Club::Hybrid4), "every set has its own");
        s.now = 0;
        Club::ALL.into_iter().filter(|c| *c != Club::Hybrid4).for_each(|c| s.turn(c));
        assert_eq!(s.clubs().collect::<Vec<_>>(), [Club::Lob]);
        s.turn(Club::Hybrid4);
        assert_eq!(s.clubs().count(), 2);
        // A file that somebody changed by hand.
        let odd = Sets { now: 7, out: [const { Vec::new() }; SETS].map(|_: Vec<Club>| Club::ALL.into()) };
        assert_eq!(odd.clubs().count(), CLUBS);
    }

    #[test]
    fn gaps_and_overlaps() {
        let y = |a: f64, b: f64| between(a * YARD, b * YARD);
        assert_eq!((y(150.0, 147.0), y(150.0, 155.0)), (Between::Same, Between::Same));
        assert_eq!((y(150.0, 138.0), y(240.0, 212.0)), (Between::Fine, Between::Fine));
        assert_eq!((y(150.0, 125.0), y(100.0, 78.0)), (Between::Hole, Between::Hole));
        // The clubs of the game itself leave no hole and do not go equally far.
        for pace in [0.7, 0.85, 1.0] {
            let far = Club::ALL[..CLUBS].iter().map(|c| yardage(c.usual(pace), Air::default()).0).collect::<Vec<_>>();
            assert!(far.windows(2).all(|w| between(w[0], w[1]) != Between::Hole), "{pace}: {far:?}");
        }
    }

    #[test]
    fn months_begin_on_their_first_day() {
        assert_eq!((calendar(0), calendar(-1), calendar(59)), ((1970, 1), (1969, 12), (1970, 3)));
        // 29 February 2028 and the day after.
        assert_eq!((calendar(21_243), calendar(21_244)), ((2028, 2), (2028, 3)));
        assert_eq!((month_of(21_243), month_of(21_244), month_of(30)), (21_215, 21_244, 0));
        let mut day = 20_000;
        while day < 22_000 {
            let from = month_of(day);
            assert!(calendar(from) == calendar(day) && calendar(from - 1) != calendar(day), "{day}");
            day += 7;
        }
    }

    #[test]
    fn weeks_become_months_after_a_season() {
        let shot = |day: i64, known| {
            let mut s = crate::shots::sample(day * 86_400 + 50_000);
            (s.club, s.known) = (Club::Iron7, known);
            s
        };
        use crate::shots::Known::*;
        // A Monday.
        let first = 20_003;
        assert_eq!(crate::progress::weekday(first as Day), 0);
        let mut all: Vec<_> = [0, 1, 6, 7, 15].map(|d| shot(first + d, Told)).into();
        all.push(shot(first + 30, Guess));
        all.push(RealShot { out: true, ..shot(first + 30, Told) });
        let weeks = over_time(all.iter(), 0);
        let seen: Vec<_> = weeks[&Club::Iron7].iter().map(|s| (s.from - first as Day, s.own.balls)).collect();
        assert_eq!(seen, [(0, 3), (7, 1), (14, 1)]);
        // In the evening it is still the day before, or the next one already.
        assert_eq!(over_time([shot(first, Told)].iter(), -80_000)[&Club::Iron7][0].from, first as Day - 7);
        all.push(shot(first + 200, Clear));
        let months = over_time(all.iter(), 0);
        assert!(months[&Club::Iron7].iter().all(|s| month_of(s.from) == s.from), "{months:?}");
        assert!(over_time([].iter(), 0).is_empty());
    }
}
