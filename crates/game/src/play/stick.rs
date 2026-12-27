// SPDX-License-Identifier: Apache-2.0
//! The right stick of a controller as the club: down is the way back, up through the middle
//! is the ball. A thumb is quicker than an arm and its stick is short, so it has a scale of its
//! own, and a stick that is let go comes back to the middle without a swing.

use bevy::math::Vec2;
use fairwhirl_core::swing::Strike;

/// Rest around the middle, and the far edge of a stick that does not quite get there.
const NEAR: f32 = 0.15;
const FAR: f32 = 0.96;
/// This far up it has hit the ball.
const PAST: f32 = 0.22;
/// Seconds from the bottom to the ball of a good flick.
const FLICK: f64 = 0.07;

#[derive(Clone, Copy, Debug, Default)]
pub struct Stick {
    low: Vec2,
    /// When it was last at the bottom, and last away from the middle.
    left: f64,
    away: f64,
    last: (f64, Vec2),
    /// Since when it has been about there.
    still: (f64, Vec2),
    on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    Idle,
    /// Share of the way back now, and at the most.
    At(f32, f32),
    /// Let go.
    Off,
    /// Its power is a share of the longest pull, too.
    Hit(Strike),
}

fn share(v: Vec2) -> f32 {
    ((-v.y - NEAR) / (FAR - NEAR)).clamp(0.0, 1.0)
}

/// How far down a stick is for a share of the way back.
pub fn pull(share: f32) -> f32 {
    NEAR + share * (FAR - NEAR)
}

impl Stick {
    pub fn on(&self) -> bool {
        self.on
    }

    /// Where the stick is at a time. Up is positive.
    pub fn feed(&mut self, t: f64, v: Vec2) -> Pull {
        if !self.on {
            if v.y > -0.25 || v.x.abs() > -v.y * 1.4 {
                return Pull::Idle;
            }
            *self = Self { low: v, left: t, away: t, last: (t, v), still: (t, v), on: true };
            return Pull::At(share(v), share(v));
        }
        let (was, from) = std::mem::replace(&mut self.last, (t, v));
        if v.y >= PAST {
            self.on = false;
            let power = share(self.low) as f64;
            if power < 0.02 {
                return Pull::Off;
            }
            let k = ((PAST - from.y) / (v.y - from.y).max(1e-3)).clamp(0.0, 1.0);
            let (at, time) = (from.lerp(v, k), (was + (t - was) * k as f64 - self.left).max(0.004));
            // A thumb goes round its joint, so half of the angle is no mistake.
            let line = ((at.x - self.low.x) / (at.y - self.low.y).max(0.2)).atan().to_degrees() as f64 * 0.5;
            return Pull::Hit(Strike { power, tempo: (FLICK / time).log2() * 0.35, line, ..Default::default() });
        }
        if v.y <= self.low.y {
            (self.low, self.left) = (v, t);
        } else if v.y < self.low.y + 0.07 {
            // Still at the bottom. No hand is quite steady.
            self.left = t;
        } else if t - self.left > 0.3 && v.y < -0.25 {
            // Slowly back up: less power.
            (self.low, self.left) = (v, t);
        }
        if v.distance(self.still.1) > 0.03 {
            self.still = (t, v);
        } else if t - self.still.0 > 0.12 && v.y < -0.25 && v.distance(from) < 0.01 {
            (self.low, self.left) = (v, t);
        }
        if v.length() > 0.25 {
            self.away = t;
        } else if t - self.away > 0.12 {
            self.on = false;
            return Pull::Off;
        }
        Pull::At(share(v), share(self.low))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::swing::{Contact, grade};

    /// Down, a pause and up again within `flick` seconds, seen `fps` times a second.
    fn swing(fps: f64, depth: f32, flick: f64, end: f32, side: f32) -> Vec<Pull> {
        let (mut s, mut out) = (Stick::default(), Vec::new());
        for i in 0..(2.0 * fps) as usize {
            let t = i as f64 / fps + 0.003;
            let k = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0) as f32;
            let y = -depth * k(0.1, 0.6) + (depth + end) * k(1.0, 1.0 + flick);
            out.push(s.feed(t, Vec2::new(side * k(1.0, 1.0 + flick), y)));
        }
        out
    }
    fn hit(all: &[Pull]) -> Option<Strike> {
        all.iter().find_map(|p| if let Pull::Hit(s) = p { Some(*s) } else { None })
    }

    #[test]
    fn good_flicks_are_good_at_every_speed_of_the_screen() {
        for fps in [30.0, 40.0, 60.0, 120.0] {
            for flick in [0.05, 0.09, 0.14, 0.2] {
                let s = hit(&swing(fps, 1.0, flick, 1.0, 0.0)).expect("a swing");
                assert!(grade(&s) >= Contact::Great, "{fps} {flick} {s:?}");
                assert!(s.power > 0.99);
            }
            let s = hit(&swing(fps, 0.6, 0.09, 0.8, 0.0)).expect("a swing");
            assert!((s.power - 0.555).abs() < 0.03, "{s:?}");
        }
    }

    #[test]
    fn letting_go_is_no_swing() {
        for fps in [30.0, 60.0] {
            // Springs go a little too far.
            for end in [0.0, 0.1, 0.18] {
                let all = swing(fps, 1.0, 0.03, end, 0.0);
                assert_eq!(hit(&all), None);
                assert!(all.contains(&Pull::Off));
            }
        }
    }

    #[test]
    fn an_angle_is_a_line() {
        let s = hit(&swing(60.0, 1.0, 0.09, 1.0, 0.5)).expect("a swing");
        assert!(s.line > 4.0 && s.line < 10.0, "{s:?}");
        assert!(grade(&s) < Contact::Great);
    }

    #[test]
    fn easing_off_takes_power_away() {
        let mut s = Stick::default();
        for i in 0..60 {
            s.feed(i as f64 / 60.0, Vec2::new(0.0, -1.0));
        }
        let mut last = Pull::Idle;
        for i in 0..90 {
            last = s.feed(1.0 + i as f64 / 60.0, Vec2::new(0.0, -1.0 + (i as f32 / 60.0).min(1.0) * 0.5));
        }
        let Pull::At(now, most) = last else { panic!("{last:?}") };
        assert!((now - most).abs() < 0.03 && most < 0.5, "{last:?}");
    }
}
