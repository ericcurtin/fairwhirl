// SPDX-License-Identifier: Apache-2.0
//! What a measured shot says about the numbers that were not measured, and about the club.
//!
//! A launch monitor sees the ball, not which club was in the hands. So every club is
//! asked how likely it makes these numbers, over the swing speed it would take. What is
//! missing is the average of the answers, weighted by how likely they are.
//!
//! How launch, spin and smash change from a tour swing to an ordinary one follows the
//! tables in `tests/published.rs`.

use crate::{Club, Launch, Surface, units::MPH};

/// The real clubs a ball is hit with through the air.
const CLUBS: usize = Club::Putter as usize;

/// Faster or steeper than this is no putt, m/s and degrees.
const PUTT_SPEED: f64 = 13.0;
const PUTT_ANGLE: f64 = 8.0;

/// The player's usual ball speed as a share of a tour player's, when nothing is known.
pub const USUAL_PACE: f64 = 0.82;

impl Club {
    /// Ball speed over club speed of a clean strike.
    pub fn smash(self) -> f64 {
        if self == Club::Putter { 1.6 } else { 1.49 - 0.0068 * (self.spec().loft - 10.5) }
    }

    /// What a real golfer gets from it, at a share of a tour player's ball speed. Slower
    /// swings launch higher and spin less.
    pub fn usual(self, share: f64) -> Launch {
        let s = self.spec();
        let p = share.clamp(0.02, 1.25);
        Launch {
            speed: s.speed * MPH * p,
            angle: s.angle + ((1.0 - p) * 16.0).clamp(-1.0, 5.0),
            direction: 0.0,
            spin: s.spin * libm::sqrt(p).min(1.05),
            axis: 0.0,
        }
    }
}

/// The measured part of a shot, m/s, degrees and rpm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Numbers {
    pub speed: f64,
    pub angle: Option<f64>,
    pub spin: Option<f64>,
    pub club_speed: Option<f64>,
}

/// What else helps to tell the club. None of it changes the shot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clues {
    /// The player's usual ball speed as a share of a tour player's.
    pub pace: Option<f64>,
    pub lie: Option<Surface>,
    /// Off the tee of a par 4 or 5.
    pub drive: bool,
    /// Clubs that stayed at home.
    pub out: [bool; CLUBS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Likely {
    pub angle: f64,
    pub spin: f64,
    pub club_speed: f64,
    /// Loft of the club in degrees.
    pub loft: f64,
    /// Ball speed as a share of a tour player's with the same club.
    pub share: f64,
    /// From 0 to 1 for each club in the order of the bag.
    pub chances: [f64; CLUBS],
}

/// A swing like this would be a putt: slow and along the ground.
pub fn is_putt(speed: f64, angle: Option<f64>) -> bool {
    speed <= PUTT_SPEED && angle.is_some_and(|a| a < PUTT_ANGLE)
}

fn bell(x: f64) -> f64 {
    -0.5 * x * x
}

impl Numbers {
    pub fn likely(&self, clues: &Clues) -> Likely {
        let speed = self.speed.max(0.05);
        let logs: [f64; CLUBS] = core::array::from_fn(|i| {
            let c = Club::ALL[i];
            if clues.out[i] {
                return f64::NEG_INFINITY;
            }
            let share = speed / (c.spec().speed * MPH);
            let u = c.usual(share);
            let mut l = swing(c, share, clues.pace) + place(c, clues);
            if let Some(a) = self.angle {
                l += bell((a - u.angle) / 2.7);
            }
            if let Some(s) = self.spin {
                l += bell(libm::log(s.max(100.0) / u.spin) / 0.22);
            }
            if let Some(v) = self.club_speed {
                // A poor strike loses speed. No strike gains much.
                let d = speed / v - c.smash() * 0.98;
                l += bell(d / if d > 0.0 { 0.045 } else { 0.055 });
            }
            l
        });
        let top = logs.iter().copied().fold(f64::MIN, f64::max);
        let mut chances = logs.map(|l| libm::exp(l - top));
        let sum: f64 = chances.iter().sum();
        chances.iter_mut().for_each(|c| *c /= sum);
        let mean = |f: &dyn Fn(Club, f64) -> f64| -> f64 {
            (0..CLUBS).map(|i| chances[i] * f(Club::ALL[i], speed / (Club::ALL[i].spec().speed * MPH))).sum()
        };
        let angle = mean(&|c, s| c.usual(s).angle);
        // Higher than usual comes with more spin.
        let lift = self.angle.map_or(1.0, |a| libm::sqrt((a.max(0.0) / angle).clamp(0.4, 1.6)));
        Likely {
            angle,
            spin: mean(&|c, s| c.usual(s).spin) * lift,
            club_speed: speed / mean(&|c, _| c.smash() * 0.98),
            loft: mean(&|c, _| c.spec().loft),
            share: mean(&|_, s| s),
            chances,
        }
    }
}

/// How likely this player swings the club at that share of tour speed, as a logarithm.
fn swing(c: Club, share: f64, pace: Option<f64>) -> f64 {
    let d = share - pace.unwrap_or(USUAL_PACE);
    let full = match (pace, d > 0.0) {
        (Some(_), true) => bell(d / 0.08),
        (Some(_), false) => bell(d / 0.12),
        (None, _) => bell(d / 0.2),
    };
    // Half swings are for wedges.
    let part = if d > 0.0 {
        0.0
    } else if c.is_wedge() {
        0.05
    } else {
        0.004
    };
    libm::log(libm::exp(full) + part + 1e-12)
}

/// How likely somebody takes this club from there.
fn place(c: Club, clues: &Clues) -> f64 {
    // The driver comes out most, the other long clubs least.
    let often = match c {
        Club::Driver => 2.5,
        Club::Wood3 => 0.7,
        Club::Wood5 | Club::Hybrid4 | Club::Iron4 => 0.6,
        _ => 1.0,
    };
    let k: f64 = match clues.lie {
        None => 1.0,
        Some(Surface::Tee) if clues.drive && c == Club::Driver => 2.0,
        Some(Surface::Tee) => 1.0,
        Some(Surface::Sand) if matches!(c, Club::Sand | Club::Lob | Club::Gap) => 3.0,
        Some(Surface::Sand) if c <= Club::Iron4 => 0.1,
        Some(_) if c == Club::Driver => 0.02,
        Some(_) => 1.0,
    };
    libm::log(k * often)
}

/// From this chance on a club is as good as known.
const CLEAR: f64 = 0.8;

impl Likely {
    /// The most likely club, and how likely it is.
    pub fn club(&self) -> (Club, f64) {
        let i = (0..CLUBS).max_by(|a, b| self.chances[*a].total_cmp(&self.chances[*b])).unwrap_or(0);
        (Club::ALL[i], self.chances[i])
    }
    /// The club, if no other comes close.
    pub fn clear(&self) -> Option<Club> {
        Some(self.club()).filter(|c| c.1 >= CLEAR).map(|c| c.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;

    /// Full swings of an ordinary golfer, with the spread of real strikes.
    fn swings(pace: f64, club: Club, rng: &mut Rng) -> Numbers {
        let poor = 1.0 - (rng.normal() * 0.05).abs();
        let share = pace * (1.0 + rng.normal() * 0.03);
        let u = club.usual(share);
        Numbers {
            speed: u.speed * poor,
            angle: Some(u.angle + rng.normal() * 2.0),
            spin: Some(u.spin * (1.0 + rng.normal() * 0.12)),
            club_speed: Some(u.speed / club.smash()),
        }
    }

    #[test]
    fn the_guess_is_the_club_or_a_neighbour() {
        let mut rng = Rng::new(11);
        for pace in [0.55, 0.7, 0.85, 1.0] {
            for club in Club::ALL[..CLUBS].iter().copied() {
                let clues = Clues { pace: Some(pace), ..Default::default() };
                let n = 200;
                let near = (0..n)
                    .filter(|_| {
                        let g = swings(pace, club, &mut rng).likely(&clues).club().0;
                        // Woods, hybrids and long irons do nearly the same.
                        (g as i32 - club as i32).abs() <= if club < Club::Iron5 { 2 } else { 1 }
                    })
                    .count();
                let least = if club < Club::Iron5 { 75 } else { 85 };
                assert!(near * 100 >= n * least, "{club:?} at {pace}: {near} of {n}");
            }
        }
    }

    #[test]
    fn a_club_called_clear_is_nearly_always_right() {
        let mut rng = Rng::new(12);
        let (mut right, mut all) = (0, 0);
        for i in 0..6000 {
            let club = Club::ALL[i % CLUBS];
            let clues = Clues { pace: Some(0.75), ..Default::default() };
            if let Some(c) = swings(0.75, club, &mut rng).likely(&clues).clear() {
                all += 1;
                right += (c == club) as u32;
            }
        }
        assert!(all > 100 && right * 100 >= all * 85, "{right} of {all}");
    }

    #[test]
    fn the_pace_comes_out_of_the_numbers() {
        let mut rng = Rng::new(13);
        for pace in [0.6, 0.75, 0.9] {
            let n = 1400;
            let sum: f64 =
                (0..n).map(|i| swings(pace, Club::ALL[i % CLUBS], &mut rng).likely(&Clues::default()).share).sum::<f64>()
                    / n as f64;
            assert!((sum - pace).abs() < 0.08, "{pace}: {sum:.2}");
        }
    }

    #[test]
    fn a_club_that_stayed_at_home_was_not_hit() {
        let l = Club::Iron7.usual(0.8);
        let shot = Numbers { speed: l.speed, angle: Some(l.angle), spin: Some(l.spin), club_speed: None };
        let mut out = [false; CLUBS];
        out[Club::Iron7 as usize] = true;
        let clues = Clues { pace: Some(0.8), out, ..Default::default() };
        let (all, less) = (shot.likely(&Clues { out: [false; CLUBS], ..clues }), shot.likely(&clues));
        assert_eq!(all.club().0, Club::Iron7);
        assert!(matches!(less.club().0, Club::Iron6 | Club::Iron8) && less.chances[Club::Iron7 as usize] == 0.0);
        assert!((less.chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_putt_is_slow_and_low() {
        assert!(is_putt(3.0, Some(2.0)) && is_putt(0.4, Some(0.0)));
        assert!(!is_putt(3.0, Some(28.0)) && !is_putt(40.0, Some(3.0)) && !is_putt(3.0, None));
    }

    #[test]
    fn odd_numbers_stay_finite() {
        let mut rng = Rng::new(14);
        for _ in 0..5000 {
            let mut some = |lo, hi| (rng.below(3) > 0).then(|| rng.range(lo, hi));
            let n = Numbers {
                angle: some(-20.0, 80.0),
                spin: some(0.0, 14_000.0),
                club_speed: some(0.1, 75.0),
                speed: rng.range(0.0, 105.0),
            };
            let l = n.likely(&Clues::default());
            let all = [l.angle, l.spin, l.club_speed, l.loft, l.share];
            assert!(all.iter().all(|v| v.is_finite() && *v > 0.0), "{n:?} {l:?}");
            assert!((l.chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
    }
}
