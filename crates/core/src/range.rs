// SPDX-License-Identifier: Apache-2.0
//! How the balls of one club lie on the range: how far, how far to a side, and how scattered.

use crate::{
    Rng,
    games::Lane,
    units::{Units, YARD},
};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// What somebody aims at on the range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    #[default]
    Flag,
    /// A ring painted on the grass, at any distance.
    Ring,
    /// A painted fairway, as wide as somebody wants it.
    Lane,
}

impl Goal {
    pub const ALL: [Goal; 3] = [Goal::Flag, Goal::Ring, Goal::Lane];
}

/// So near and so far a ring can be painted, and so narrow and so wide a fairway, in yards or metres, whichever somebody uses.
pub const FAR: (u16, u16) = (30, 280);
pub const WIDE: (u16, u16) = (15, 60);
pub const STEP: u16 = 5;
/// After so many balls the ring moves by itself. 0 is never.
pub const EVERY: [u8; 5] = [0, 1, 3, 5, 10];

/// What the next ball is played at, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The nearest flag is 0.
    Flag(usize),
    Ring(Ring),
    Lane(Lane),
    /// A flag that somebody has moved.
    Place(DVec2),
}

impl Default for Target {
    fn default() -> Self {
        Target::Flag(0)
    }
}

impl Target {
    /// As far, or as wide, as a round number in these units says.
    pub fn ring(far: u16, u: Units) -> Self {
        Target::Ring(Ring::at(metres(far, u)))
    }
    pub fn lane(wide: u16, u: Units) -> Self {
        Target::Lane(Lane::new(metres(wide, u)))
    }
    /// Whether a ball was good, from where it came down and where it stopped. A flag has no edge.
    pub fn holds(&self, land: DVec2, end: DVec2) -> Option<bool> {
        match self {
            Target::Flag(_) | Target::Place(_) => None,
            Target::Ring(r) => Some(r.off(land, end) <= r.radius),
            Target::Lane(l) => Some(l.holds(end)),
        }
    }
}

fn metres(n: u16, u: Units) -> f64 {
    n as f64 * if u == Units::Metres { 1.0 } else { YARD }
}

/// A ring straight on from the tee: its middle, and its radius, which grows with the distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub mid: DVec2,
    pub radius: f64,
}

impl Ring {
    /// So many metres from the tee.
    pub fn at(far: f64) -> Self {
        Ring { mid: DVec2::new(0.0, -far), radius: (far * 0.06).max(3.0) }
    }
    /// How far a ball was from the middle where it came down or where it stopped, whichever is nearer.
    pub fn off(&self, land: DVec2, end: DVec2) -> f64 {
        land.distance(self.mid).min(end.distance(self.mid))
    }
}

/// Another distance for the ring, from the shortest to the longest, never the same one twice in a row.
pub fn another(r: &mut Rng, now: u16, short: u16, long: u16) -> u16 {
    let (short, long) = (short.min(long).max(FAR.0), long.max(short).min(FAR.1));
    let n = ((long - short) / STEP) as usize + 1;
    let at = |i: usize| short + i as u16 * STEP;
    match (0..n).find(|i| at(*i) == now) {
        Some(_) if n == 1 => now,
        // One of all the others.
        Some(old) => at((old + 1 + r.below(n - 1)) % n),
        None => at(r.below(n)),
    }
}

/// From so many balls on there is something to say about how they scatter.
pub const ENOUGH: usize = 5;
/// Half axes of the ellipse in standard deviations. Where balls scatter evenly around the middle, two of three are inside:
/// 1 - exp(-r * r / 2) = 2 / 3.
const TWO_THIRDS: f64 = 1.482;

/// One ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub carry: f64,
    /// Metres to the right of the line.
    pub offline: f64,
    /// Where it came down, on the ground from above.
    pub at: DVec2,
}

/// Metres. `off` values are standard deviations, 0 for a single ball.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pattern {
    pub balls: usize,
    pub carry: f64,
    pub carry_off: f64,
    pub offline: f64,
    pub offline_off: f64,
    pub ellipse: Option<Ellipse>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub mid: DVec2,
    /// Both half axes, the longer one first.
    pub long: DVec2,
    pub wide: DVec2,
}

impl Ellipse {
    /// A point of the edge, once round for `turn` from 0 to 1.
    pub fn edge(&self, turn: f64) -> DVec2 {
        let a = turn * core::f64::consts::TAU;
        self.mid + self.long * libm::cos(a) + self.wide * libm::sin(a)
    }
    pub fn holds(&self, p: DVec2) -> bool {
        let d = p - self.mid;
        let (x, y) = (d.dot(self.long) / self.long.length_squared(), d.dot(self.wide) / self.wide.length_squared());
        x * x + y * y <= 1.0
    }
}

pub fn pattern(hits: impl Iterator<Item = Hit> + Clone) -> Pattern {
    let balls = hits.clone().count();
    if balls == 0 {
        return Pattern::default();
    }
    let n = balls as f64;
    // Out of a few balls the scatter of all that could be hit.
    let less = (n - 1.0).max(1.0);
    let of = |f: fn(&Hit) -> f64| {
        let mean = hits.clone().map(|h| f(&h)).sum::<f64>() / n;
        (mean, libm::sqrt(hits.clone().map(|h| (f(&h) - mean) * (f(&h) - mean)).sum::<f64>() / less))
    };
    let ((carry, carry_off), (offline, offline_off)) = (of(|h| h.carry), of(|h| h.offline));
    let ellipse = (balls >= ENOUGH).then(|| {
        let mid = hits.clone().map(|h| h.at).sum::<DVec2>() / n;
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for d in hits.clone().map(|h| h.at - mid) {
            (xx, xy, yy) = (xx + d.x * d.x / less, xy + d.x * d.y / less, yy + d.y * d.y / less);
        }
        // The axes of the scatter itself, whichever way they lie.
        let (half, apart) = ((xx + yy) / 2.0, libm::hypot((xx - yy) / 2.0, xy));
        let turn = libm::atan2(2.0 * xy, xx - yy) / 2.0;
        let way = DVec2::new(libm::cos(turn), libm::sin(turn));
        // Not a line, even if all balls lie in one.
        let long = |v: f64| (libm::sqrt(v.max(0.0)) * TWO_THIRDS).max(0.5);
        Ellipse { mid, long: way * long(half + apart), wide: way.perp() * long(half - apart) }
    });
    Pattern { balls, carry, carry_off, offline, offline_off, ellipse }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn the_ring_goes_everywhere_between_the_shortest_and_the_longest_but_never_stays() {
        let (mut r, mut now, mut seen) = (Rng::new(3), 150, Vec::new());
        for _ in 0..400 {
            let next = another(&mut r, now, 80, 120);
            assert!(next != now && (80..=120).contains(&next) && next.is_multiple_of(STEP), "{now} {next}");
            now = next;
            if !seen.contains(&next) {
                seen.push(next);
            }
        }
        assert_eq!(seen.len(), 9, "{seen:?}");
        assert_eq!(another(&mut r, 100, 100, 100), 100, "there is no other one");
        assert!((FAR.0..=FAR.1).contains(&another(&mut r, 100, 0, 900)));
    }

    #[test]
    fn a_ball_that_comes_down_or_stops_near_the_middle_is_near() {
        let ring = Ring::at(200.0);
        assert_eq!((ring.mid, ring.radius), (DVec2::new(0.0, -200.0), 12.0));
        let (short, on) = (DVec2::new(0.0, -180.0), DVec2::new(3.0, -204.0));
        assert_eq!((ring.off(short, on), ring.off(on, short), ring.off(short, short)), (5.0, 5.0, 20.0));
        assert_eq!(Ring::at(30.0).radius, 3.0, "one can still see it");
    }

    #[test]
    fn a_target_says_which_balls_were_good() {
        let (short, on) = (DVec2::new(0.0, -120.0), DVec2::new(4.0, -99.0));
        let ring = Target::ring(100, Units::Metres);
        assert_eq!(
            (ring.holds(short, on), ring.holds(on, short), ring.holds(short, short)),
            (Some(true), Some(true), Some(false))
        );
        // In yards it is nearer.
        let Target::Ring(r) = Target::ring(100, Units::Yards) else { panic!() };
        assert!((r.mid.y + 91.44).abs() < 1e-9);
        // Only where it stops counts on a fairway.
        let lane = Target::lane(20, Units::Metres);
        let (left, far) = (DVec2::new(-10.5, -200.0), DVec2::new(-9.5, -230.0));
        assert_eq!((lane.holds(left, far), lane.holds(far, left)), (Some(true), Some(false)));
        assert_eq!(Target::Flag(3).holds(on, on), None);
    }

    fn hit(x: f64, y: f64) -> Hit {
        Hit { carry: y, offline: x, at: DVec2::new(x, y) }
    }

    #[test]
    fn a_few_balls_by_hand() {
        assert_eq!(pattern([].into_iter()), Pattern::default());
        let one = pattern([hit(3.0, 150.0)].into_iter());
        assert_eq!((one.balls, one.carry, one.carry_off, one.offline, one.offline_off), (1, 150.0, 0.0, 3.0, 0.0));
        assert!(one.ellipse.is_none());
        let all = [hit(-2.0, 140.0), hit(0.0, 150.0), hit(2.0, 160.0), hit(4.0, 150.0)];
        let p = pattern(all.into_iter());
        assert_eq!((p.balls, p.carry, p.offline), (4, 150.0, 1.0));
        assert!((p.carry_off - 8.165).abs() < 0.001 && (p.offline_off - 2.582).abs() < 0.001);
        assert!(p.ellipse.is_none(), "too few to say");
    }

    /// Balls that go long when they go right: the ellipse lies across, and holds two of three.
    #[test]
    fn the_ellipse_lies_as_the_balls_do() {
        let mut r = Rng::new(5);
        let way = DVec2::new(0.6, 0.8);
        let all: Vec<_> = (0..6000)
            .map(|_| DVec2::new(10.0, 200.0) + way * r.normal() * 12.0 + way.perp() * r.normal() * 4.0)
            .map(|p| hit(p.x, p.y))
            .collect();
        let e = pattern(all.iter().copied()).ellipse.unwrap();
        assert!(e.mid.distance(DVec2::new(10.0, 200.0)) < 0.6, "{e:?}");
        assert!(e.long.normalize().dot(way).abs() > 0.999, "{e:?}");
        assert!((e.long.length() - 12.0 * TWO_THIRDS).abs() < 0.6 && (e.wide.length() - 4.0 * TWO_THIRDS).abs() < 0.3, "{e:?}");
        let share = all.iter().filter(|h| e.holds(h.at)).count() as f64 / all.len() as f64;
        assert!((share - 2.0 / 3.0).abs() < 0.02, "{share}");
        assert!((0..8).all(|i| e.holds(e.mid + (e.edge(i as f64 / 8.0) - e.mid) * 0.99)));
    }

    #[test]
    fn the_same_ball_again_and_again() {
        let e = pattern(core::iter::repeat_n(hit(1.0, 90.0), 9)).ellipse.unwrap();
        assert!(e.long.is_finite() && e.wide.is_finite() && e.holds(DVec2::new(1.0, 90.2)), "{e:?}");
    }
}
