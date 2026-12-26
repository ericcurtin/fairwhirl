// SPDX-License-Identifier: Apache-2.0
//! Turns a pull-and-flick gesture into a strike, and a strike into a launch.
//! Everything uses event timestamps, so frame rate never changes a shot.

use crate::{Club, Launch, Rng, Surface};
use alloc::{vec, vec::Vec};
use serde::{Deserialize, Serialize};

/// A pointer or stick position. Units: 1.0 is a full pull. y grows downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Seconds.
    pub t: f64,
    pub x: f64,
    pub y: f64,
}

/// What the player's hands did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Strike {
    /// Share of full power, 0 to 1.1.
    pub power: f64,
    /// Tempo error: negative is slow, positive is snatched. 0 is ideal.
    pub tempo: f64,
    /// Degrees right of straight.
    pub line: f64,
    /// Bend of the flick, positive bends right.
    pub bend: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Contact {
    #[default]
    Poor,
    Fair,
    Good,
    Great,
    Perfect,
}

impl Contact {
    pub fn label(self) -> &'static str {
        match self {
            Contact::Poor => "Mishit",
            Contact::Fair => "Fair",
            Contact::Good => "Good",
            Contact::Great => "Great",
            Contact::Perfect => "Pure!",
        }
    }
    /// Counts towards the good strikes ring.
    pub fn is_good(self) -> bool {
        self >= Contact::Good
    }
}

/// How much of the player's error reaches the ball.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Assist {
    #[default]
    Relaxed,
    Standard,
    Expert,
}

impl Assist {
    fn scale(self) -> f64 {
        match self {
            Assist::Relaxed => 0.45,
            Assist::Standard => 0.75,
            Assist::Expert => 1.0,
        }
    }
}

/// Time from the bottom of the pull to the ball for an ideal flick.
const IDEAL_FLICK: f64 = 0.16;

/// Follows one gesture. Feed it samples in time order.
#[derive(Clone, Debug, Default)]
pub struct Gesture {
    origin: Option<Sample>,
    low: Option<Sample>,
    path: Vec<Sample>,
    done: bool,
}

impl Gesture {
    pub fn begin(&mut self, s: Sample) {
        *self = Self { origin: Some(s), low: Some(s), path: vec![s], done: false };
    }
    pub fn active(&self) -> bool {
        self.origin.is_some() && !self.done
    }
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    /// Current pull, 0 to 1.1. Drives the backswing pose and the power guide.
    pub fn pull(&self) -> f64 {
        match (self.origin, self.path.last()) {
            (Some(o), Some(p)) if !self.done => (p.y - o.y).clamp(0.0, 1.1),
            _ => 0.0,
        }
    }
    /// Deepest pull so far.
    pub fn power(&self) -> f64 {
        match (self.origin, self.low) {
            (Some(o), Some(l)) => (l.y - o.y).clamp(0.0, 1.1),
            _ => 0.0,
        }
    }
    /// Returns the strike once the flick passes the ball.
    pub fn feed(&mut self, s: Sample) -> Option<Strike> {
        let (origin, low) = (self.origin?, self.low?);
        let last = *self.path.last()?;
        if self.done || !(s.t.is_finite() && s.x.is_finite() && s.y.is_finite()) || s.t < last.t {
            return None;
        }
        self.path.push(s);
        if s.y >= low.y {
            // Still pulling: the flick has not begun.
            self.low = Some(s);
            self.path = vec![s];
            return None;
        }
        // A slow drift back up lowers the power instead of hitting.
        let power = (low.y - origin.y).clamp(0.0, 1.1);
        if s.y > origin.y {
            if s.t - low.t > 0.6 {
                self.low = Some(s);
                self.path = vec![s];
            }
            return None;
        }
        if power < 0.04 {
            return None;
        }
        self.done = true;
        // Where and when it crossed the ball line.
        let f = if last.y > s.y { (last.y - origin.y).max(0.0) / (last.y - s.y) } else { 1.0 };
        let hit = Sample { t: last.t + (s.t - last.t) * f, x: last.x + (s.x - last.x) * f, y: origin.y };
        let time = (hit.t - low.t).max(0.001);
        let rise = (low.y - hit.y).max(0.05);
        let line = libm::atan2(hit.x - low.x, rise).to_degrees();
        // Largest offset from the straight chord is the bend.
        let mut bend = 0.0f64;
        for p in &self.path {
            let k = ((low.y - p.y) / rise).clamp(0.0, 1.0);
            let off = low.x + (hit.x - low.x) * k - p.x;
            if off.abs() > bend.abs() {
                bend = off;
            }
        }
        // Short pulls have less distance to cover, so they get less time.
        let ideal = IDEAL_FLICK * (0.45 + 0.55 * power);
        Some(Strike { power, tempo: libm::log2(ideal / time), line, bend: bend / rise * 60.0 })
    }
}

/// The timing version for keyboard: hold to load power, tap again at the ball.
/// `late` is seconds after the ideal moment, negative for early.
pub fn timed_strike(power: f64, late: f64) -> Strike {
    let late = if late.is_finite() { late.clamp(-0.5, 0.5) } else { 0.5 };
    Strike { power: power.clamp(0.0, 1.1), tempo: 0.0, line: late * 45.0, bend: late * 30.0 }
}

/// What the player asked for before swinging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Intent {
    /// -1 full draw to 1 full fade.
    pub shape: f64,
    /// -1 topspin (low, runs) to 1 backspin (high, stops).
    pub spin: f64,
}

/// A golfer's effect on a shot. Not used when a launch monitor measures it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    /// Ball speed relative to a tour player.
    pub strength: f64,
    /// 0 to 1. Shrinks direction errors.
    pub control: f64,
    /// 0 to 1. Strengthens chosen spin and shape.
    pub spin: f64,
    /// 0 to 1. Reduces the cost of bad lies.
    pub recovery: f64,
    /// 0 to 1. Steadies putts.
    #[serde(default)]
    pub putting: f64,
}

impl Default for Skill {
    fn default() -> Self {
        Self { strength: 0.86, control: 0.5, spin: 0.5, recovery: 0.5, putting: 0.5 }
    }
}

/// Slope under the feet, degrees. `up` is towards the target, `side` is ball
/// above the feet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    pub up: f64,
    pub side: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Situation {
    pub club: Club,
    pub lie: Surface,
    pub stance: Stance,
    pub skill: Skill,
    pub intent: Intent,
    pub assist: Assist,
}

/// Errors inside this are treated as none.
const DEAD_LINE: f64 = 1.5;

pub fn grade(s: &Strike) -> Contact {
    let line = (s.line.abs() - DEAD_LINE).max(0.0) / 5.0;
    let tempo = (s.tempo.abs() - 0.35).max(0.0) / 0.55;
    let e = libm::hypot(line, tempo) + (s.power - 1.02).max(0.0) * 6.0;
    match e {
        e if e < 0.12 => Contact::Perfect,
        e if e < 0.5 => Contact::Great,
        e if e < 1.1 => Contact::Good,
        e if e < 2.2 => Contact::Fair,
        _ => Contact::Poor,
    }
}

/// Spread a golfer adds even to a good swing. A pure strike nearly removes it.
fn wobble(skill: f64, contact: Contact) -> f64 {
    let loose = 1.0 - skill.clamp(0.0, 1.0);
    let miss = match contact {
        Contact::Perfect => 0.25,
        Contact::Great => 0.6,
        _ => 1.0,
    };
    loose * loose * miss
}

/// The launch for a strike. `rng` adds the small spread of the lie and the golfer.
pub fn resolve(strike: &Strike, sit: &Situation, rng: &mut Rng) -> (Launch, Contact) {
    let contact = grade(strike);
    if sit.club == Club::Putter {
        return (putt(strike, sit, contact, rng), contact);
    }
    let err = sit.assist.scale() * (1.15 - 0.5 * sit.skill.control.clamp(0.0, 1.0));
    let dead = |v: f64, d: f64| v.signum() * (v.abs() - d).max(0.0);
    let line = dead(strike.line, DEAD_LINE).clamp(-35.0, 35.0) * err;
    let bend = dead(strike.bend, 2.0).clamp(-40.0, 40.0) * err;
    let tempo = dead(strike.tempo, 0.35).clamp(-2.0, 2.0) * err;

    let feel = sit.lie.feel();
    let relief = 0.5 * sit.skill.recovery.clamp(0.0, 1.0);
    let keep = |v: f64| v + (1.0 - v) * relief;
    let mut l = sit.club.launch(strike.power, sit.skill.strength);
    // A driver off the deck is hard work.
    let deck = if sit.club == Club::Driver && sit.lie != Surface::Tee { 0.93 } else { 1.0 };
    let quality = match contact {
        Contact::Perfect => 1.012,
        Contact::Great => 1.0,
        Contact::Good => 0.985,
        Contact::Fair => 0.955,
        Contact::Poor => 0.90,
    };
    l.speed *= quality * keep(feel.speed) * deck * (1.0 - 0.05 * tempo.abs());
    l.spin *= keep(feel.spin) * (1.0 + 0.08 * tempo);
    l.angle += tempo * -1.6 + sit.stance.up * 0.8;

    let k = 0.6 + 0.8 * sit.skill.spin;
    l.angle += sit.intent.spin * 1.6 * k;
    l.spin *= 1.0 + sit.intent.spin * 0.22 * k;
    // A shaped shot starts on the other side of the line and comes back.
    let shape = sit.intent.shape.clamp(-1.0, 1.0);
    l.direction = -shape * 3.4 * k + line * 0.45 - sit.stance.side * 0.25;
    l.axis = shape * 9.5 * k + line * 0.9 + bend * 0.7 - sit.stance.side * 0.7;
    let spread = feel.spread * (1.0 - relief) * sit.assist.scale();
    l.direction += rng.normal() * (spread * 0.5 + wobble(sit.skill.control, contact) * 1.5);
    l.speed *= 1.0 + rng.normal() * spread * 0.008;

    l.angle = l.angle.clamp(3.0, 70.0);
    l.axis = l.axis.clamp(-60.0, 60.0);
    l.spin = l.spin.clamp(300.0, 13_000.0);
    (l, contact)
}

/// Power 1 rolls this far on a level green, metres.
pub const LONG_PUTT: f64 = 25.0;

/// Ball speed that rolls `d` metres on a level green.
pub fn putt_speed(d: f64) -> f64 {
    let r = Surface::Green.feel().roll;
    libm::sqrt(2.0 * r * 9.81 * d.max(0.0))
}

/// The pull that rolls a putt `d` metres on the level. Short putts get a finer scale.
pub fn putt_power(d: f64) -> f64 {
    libm::sqrt((d / LONG_PUTT).clamp(0.0, 1.21))
}

fn putt(strike: &Strike, sit: &Situation, contact: Contact, rng: &mut Rng) -> Launch {
    let err = sit.assist.scale() * (0.5 - 0.3 * sit.skill.putting.clamp(0.0, 1.0));
    let loose = wobble(sit.skill.putting, contact);
    let line = strike.line.signum() * (strike.line.abs() - DEAD_LINE).max(0.0);
    Launch {
        speed: putt_speed(strike.power * strike.power * LONG_PUTT) * (1.0 + rng.normal() * loose * 0.06),
        angle: 0.0,
        direction: (line * err + rng.normal() * loose * 1.6).clamp(-15.0, 15.0),
        spin: 0.0,
        axis: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sit(club: Club) -> Situation {
        Situation {
            club,
            lie: Surface::Fairway,
            stance: Stance::default(),
            skill: Skill::default(),
            intent: Intent::default(),
            assist: Assist::Standard,
        }
    }

    fn flick(power: f64, dx: f64, time: f64, hz: f64) -> Option<Strike> {
        let mut g = Gesture::default();
        g.begin(Sample { t: 0.0, x: 0.0, y: 0.0 });
        let n = (0.7 * hz) as usize;
        for i in 1..=n {
            let k = i as f64 / n as f64;
            assert!(g.feed(Sample { t: 0.7 * k, x: 0.0, y: power * k }).is_none());
        }
        let mut i = 1;
        loop {
            let t = i as f64 / hz;
            let k = t / time;
            if let Some(s) = g.feed(Sample { t: 0.7 + t, x: dx * k, y: power * (1.0 - k) }) {
                return Some(s);
            }
            if k > 3.0 {
                return None;
            }
            i += 1;
        }
    }

    #[test]
    fn same_swing_at_any_sampling_rate() {
        let a = flick(0.9, 0.05, 0.16, 1000.0).unwrap();
        for hz in [60.0, 125.0, 240.0] {
            let b = flick(0.9, 0.05, 0.16, hz).unwrap();
            assert!((a.power - b.power).abs() < 0.01);
            assert!((a.line - b.line).abs() < 0.3, "{a:?} {b:?}");
            assert!((a.tempo - b.tempo).abs() < 0.12, "{a:?} {b:?}");
        }
    }

    #[test]
    fn straight_flick_is_pure_and_crooked_is_not() {
        let good = flick(1.0, 0.0, 0.16, 240.0).unwrap();
        assert_eq!(grade(&good), Contact::Perfect);
        let bad = flick(1.0, 0.35, 0.16, 240.0).unwrap();
        assert!(grade(&bad) < Contact::Good);
        let mut r = Rng::new(1);
        let (l, _) = resolve(&bad, &sit(Club::Iron7), &mut r);
        assert!(l.direction > 0.5 && l.axis > 0.0);
    }

    #[test]
    fn slow_return_never_hits() {
        let mut g = Gesture::default();
        g.begin(Sample { t: 0.0, x: 0.0, y: 0.0 });
        g.feed(Sample { t: 0.5, x: 0.0, y: 0.8 });
        for i in 0..200 {
            let k = i as f64 / 199.0;
            assert!(g.feed(Sample { t: 0.5 + k * 6.0, x: 0.0, y: 0.8 - 0.79 * k }).is_none());
        }
        assert!(g.power() < 0.2);
    }

    #[test]
    fn spin_choice_changes_height() {
        let s = Strike { power: 1.0, ..Default::default() };
        let mut r = Rng::new(1);
        let mut hi = sit(Club::Iron7);
        hi.intent.spin = 1.0;
        let mut lo = hi;
        lo.intent.spin = -1.0;
        let (a, b) = (resolve(&s, &hi, &mut r).0, resolve(&s, &lo, &mut r).0);
        assert!(a.angle > b.angle && a.spin > b.spin);
    }

    #[test]
    fn putt_power_round_trips() {
        let mut s = sit(Club::Putter);
        s.skill.putting = 1.0;
        for d in [1.0, 3.0, 9.0, 20.0] {
            let p = putt_power(d);
            let l = resolve(&Strike { power: p, ..Default::default() }, &s, &mut Rng::new(1)).0;
            assert!((l.speed - putt_speed(d)).abs() < 1e-9);
        }
    }

    #[test]
    fn wild_input_is_plausible() {
        let mut r = Rng::new(9);
        for _ in 0..2000 {
            let s = Strike {
                power: r.range(0.0, 1.1),
                tempo: r.range(-9.0, 9.0),
                line: r.range(-90.0, 90.0),
                bend: r.range(-200.0, 200.0),
            };
            let mut q = sit(Club::ALL[r.below(15)]);
            q.lie = Surface::ALL[r.below(12)];
            q.stance = Stance { up: r.range(-20.0, 20.0), side: r.range(-20.0, 20.0) };
            let (l, _) = resolve(&s, &q, &mut r);
            assert!(l.plausible(), "{l:?}");
        }
    }
}
