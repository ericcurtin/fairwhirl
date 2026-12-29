// SPDX-License-Identifier: Apache-2.0
//! How the balls of one club lie on the range: how far, how far to a side, and how scattered.

use glam::DVec2;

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
    use crate::Rng;
    use alloc::vec::Vec;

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
