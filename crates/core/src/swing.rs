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
    /// Share of full power, 0 to 1.
    pub power: f64,
    /// Tempo error: negative is slow, positive is snatched. 0 is ideal.
    pub tempo: f64,
    /// Slant of the way up, degrees to the right. The ball starts on that side and curves back.
    pub line: f64,
    /// Bend of the flick, positive bends right.
    pub bend: f64,
    /// Power boost, 0 to 1. Only a full swing has it, and only on screen.
    #[serde(default)]
    pub boost: f64,
}

impl Strike {
    /// The boost that counts.
    pub fn boosted(&self) -> f64 {
        if self.power >= FULL { self.boost.clamp(0.0, 1.0) } else { 0.0 }
    }
    /// How much of the spin in the air is left to the player: a boost takes most of it.
    pub fn spare(&self) -> f64 {
        1.0 - 0.6 * self.boosted()
    }
}

/// From this share of the power on a swing is a full one.
pub const FULL: f64 = 0.95;

/// What a boost adds to the ball speed. Before there was a boost a pull could go on to 110 %,
/// so nothing flies further than it did then.
pub const BOOST: f64 = 0.06;

/// How much more every mistake counts with a boost.
const RISK: f64 = 0.9;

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Assist {
    #[default]
    Relaxed,
    Standard,
    Expert,
    /// Nor does anybody choose the club or show where it goes.
    Bare,
}

impl Assist {
    pub const ALL: [Assist; 4] = [Assist::Relaxed, Assist::Standard, Assist::Expert, Assist::Bare];

    fn scale(self) -> f64 {
        match self {
            Assist::Relaxed => 0.45,
            Assist::Standard => 0.75,
            Assist::Expert | Assist::Bare => 1.0,
        }
    }
    /// A slanted swing starts the ball on one side and curves it back past the line. With less help it starts less far
    /// out, so it ends wider of the line, and flies just as far.
    fn start(self) -> f64 {
        match self {
            Assist::Relaxed => 1.0,
            Assist::Standard => 0.65,
            Assist::Expert | Assist::Bare => 0.35,
        }
    }
    /// How much more chance there is in where it starts.
    fn loose(self) -> f64 {
        match self {
            Assist::Relaxed => 1.0,
            Assist::Standard => 1.5,
            Assist::Expert | Assist::Bare => 2.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Assist::Relaxed => "Relaxed",
            Assist::Standard => "Standard",
            Assist::Expert => "Expert",
            Assist::Bare => "No help",
        }
    }
}

/// Time from the bottom of the pull to the ball for an ideal flick.
const IDEAL_FLICK: f64 = 0.16;

/// Seconds to hold still at the end of a full pull until the boost is there.
pub const HOLD: f64 = 0.45;
/// No hand is quite still.
const TREMBLE: f64 = 0.04;
/// Longer without news means that the hand has rested, seconds.
const REST: f64 = 0.03;

/// Follows one gesture. Feed it samples in time order.
#[derive(Clone, Debug, Default)]
pub struct Gesture {
    origin: Option<Sample>,
    low: Option<Sample>,
    path: Vec<Sample>,
    /// Where it has been about since when, and until when.
    still: Option<(Sample, f64)>,
    hot: bool,
    done: bool,
}

impl Gesture {
    pub fn begin(&mut self, s: Sample) {
        *self = Self { origin: Some(s), low: Some(s), path: vec![s], still: Some((s, s.t)), hot: false, done: false };
    }
    pub fn active(&self) -> bool {
        self.origin.is_some() && !self.done
    }
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    /// Current pull, 0 to 1. Drives the backswing pose and the power guide.
    pub fn pull(&self) -> f64 {
        match (self.origin, self.path.last()) {
            (Some(o), Some(p)) if !self.done => (p.y - o.y).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
    /// Deepest pull so far.
    pub fn power(&self) -> f64 {
        match (self.origin, self.low) {
            (Some(o), Some(l)) => (l.y - o.y).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
    /// How far the boost has loaded, 0 to 1. At 1 it stays for the way up.
    pub fn heat(&self) -> f64 {
        match self.still {
            _ if self.hot => 1.0,
            Some((s, till)) if self.active() && self.pull() >= FULL => ((till - s.t) / HOLD).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
    /// How far the way up has gone to the right.
    pub fn slant(&self) -> f64 {
        self.low.zip(self.path.last()).map_or(0.0, |(l, p)| p.x - l.x)
    }
    /// The hand has not moved until `t`: nothing is heard of one that rests.
    pub fn rest(&mut self, t: f64) {
        let Some((_, till)) = &mut self.still else { return };
        if self.done || !t.is_finite() || t <= *till {
            return;
        }
        *till = t;
        self.hot |= self.heat() >= 1.0;
        // The way up begins when it leaves the bottom.
        if let ([p], Some(l)) = (&mut self.path[..], &mut self.low) {
            (p.t, l.t) = (t, t);
        }
    }
    /// Returns the strike once the flick passes the ball.
    pub fn feed(&mut self, s: Sample) -> Option<Strike> {
        let last = *self.path.last()?;
        if self.done || !(s.t.is_finite() && s.x.is_finite() && s.y.is_finite()) || s.t < last.t {
            return None;
        }
        if s.t - last.t > REST {
            self.rest(s.t - REST * 0.25);
        }
        match &mut self.still {
            Some((a, till)) if libm::hypot(s.x - a.x, s.y - a.y) < TREMBLE => *till = s.t,
            a => *a = Some((s, s.t)),
        }
        let (origin, low) = (self.origin?, self.low?);
        let last = *self.path.last()?;
        self.path.push(s);
        self.hot |= self.heat() >= 1.0;
        if s.y >= low.y {
            // Still pulling: the flick has not begun.
            self.low = Some(s);
            self.path = vec![s];
            return None;
        }
        if low.y - s.y < TREMBLE * 0.5 {
            // As good as still at the bottom.
            self.low = Some(Sample { t: s.t, ..low });
            self.path = vec![s];
            return None;
        }
        // A slow drift back up lowers the power instead of hitting.
        let power = (low.y - origin.y).clamp(0.0, 1.0);
        if s.y > origin.y {
            if s.t - low.t > 0.6 {
                self.low = Some(s);
                self.path = vec![s];
                self.hot &= self.power() >= FULL;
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
        Some(Strike { power, tempo: libm::log2(ideal / time), line, bend: bend / rise * 60.0, boost: self.hot as u8 as f64 })
    }
}

/// The timing version for keyboard: hold to load power, tap again at the ball.
/// `late` is seconds after the ideal moment, negative for early.
pub fn timed_strike(power: f64, late: f64) -> Strike {
    let late = if late.is_finite() { late.clamp(-0.5, 0.5) } else { 0.5 };
    Strike { power: power.clamp(0.0, 1.0), line: late * 45.0, ..Default::default() }
}

/// What the player asked for before swinging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Intent {
    /// -1 full draw to 1 full fade.
    pub shape: f64,
    /// -1 low, with little spin, to 1 high, with much.
    pub spin: f64,
}

/// The kind of a shot on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotKind {
    #[default]
    Full,
    /// Low, under trees and wind.
    Punch,
    /// Half a swing with a wedge, and the whole meter for it.
    Pitch,
    /// Low and short, then it runs.
    Chip,
    /// Straight up and down again.
    Flop,
}

impl ShotKind {
    pub const ALL: [Self; 5] = [Self::Full, Self::Punch, Self::Pitch, Self::Chip, Self::Flop];

    pub fn name(self) -> &'static str {
        match self {
            ShotKind::Full => "Full",
            ShotKind::Punch => "Punch",
            ShotKind::Pitch => "Pitch",
            ShotKind::Chip => "Chip",
            ShotKind::Flop => "Flop",
        }
    }
    /// Whether this club can do it.
    pub fn fits(self, club: Club) -> bool {
        match self {
            ShotKind::Full => true,
            ShotKind::Punch => !matches!(club, Club::Driver | Club::Putter | Club::Sand | Club::Lob),
            ShotKind::Pitch => club.is_wedge(),
            ShotKind::Chip => club >= Club::Iron7 && club != Club::Putter,
            ShotKind::Flop => matches!(club, Club::Sand | Club::Lob),
        }
    }
    /// The next one for this club.
    pub fn next(self, club: Club) -> Self {
        let i = self as usize;
        (1..=5).map(|k| Self::ALL[(i + k) % 5]).find(|k| k.fits(club)).unwrap_or_default()
    }
    /// The same with another club, or a full swing.
    pub fn with(self, club: Club) -> Self {
        if self.fits(club) { self } else { ShotKind::Full }
    }
    /// A pull to the end of the meter as a share of a full swing.
    pub fn top(self) -> f64 {
        match self {
            ShotKind::Full => 1.0,
            ShotKind::Punch => 0.88,
            ShotKind::Pitch => 0.70,
            ShotKind::Chip => 0.45,
            ShotKind::Flop => 0.78,
        }
    }
    /// Factor and extra degrees of the launch angle, and factor of the spin.
    fn flight(self) -> (f64, f64, f64) {
        match self {
            ShotKind::Full | ShotKind::Pitch => (1.0, 0.0, 1.0),
            ShotKind::Punch => (0.62, 0.0, 0.80),
            ShotKind::Chip => (0.62, 0.0, 0.75),
            ShotKind::Flop => (1.0, 15.0, 1.1),
        }
    }
    /// How much more a mistake counts.
    fn risk(self) -> f64 {
        if self == ShotKind::Flop { 1.5 } else { 1.0 }
    }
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
    pub kind: ShotKind,
}

/// Errors inside this are treated as none.
const DEAD_LINE: f64 = 1.5;
/// A slant past this is too much of it.
const WIDE: f64 = 12.0;

pub fn grade(s: &Strike) -> Contact {
    let line = (s.line.abs() - DEAD_LINE).max(0.0) / 5.0;
    let tempo = (s.tempo.abs() - 0.35).max(0.0) / 0.55;
    let e = libm::hypot(line, tempo) * (1.0 + RISK * s.boosted());
    match e {
        e if e < 0.12 => Contact::Perfect,
        e if e < 0.5 => Contact::Great,
        e if e < 1.1 => Contact::Good,
        e if e < 2.2 => Contact::Fair,
        _ => Contact::Poor,
    }
}

/// What a good player misses by in two swings of three: degrees of slant, and tempo.
const GOOD_HANDS: (f64, f64) = (3.05, 0.30);

/// The word for a strike. The ball forgives more than that: a good player hears Perfect about once in eight full shots.
pub fn word(s: &Strike, contact: Contact) -> Contact {
    let miss = libm::hypot(s.line / GOOD_HANDS.0, s.tempo / GOOD_HANDS.1) * (1.0 + RISK * s.boosted());
    if contact == Contact::Perfect && miss > 0.517 { Contact::Great } else { contact }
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
    let kind = sit.kind.with(sit.club);
    let boost = if kind == ShotKind::Full { strike.boosted() } else { 0.0 };
    let err = sit.assist.scale() * (1.15 - 0.5 * sit.skill.control.clamp(0.0, 1.0)) * (1.0 + RISK * boost) * kind.risk();
    let dead = |v: f64, d: f64| v.signum() * (v.abs() - d).max(0.0);
    let line = dead(strike.line, DEAD_LINE).clamp(-35.0, 35.0) * err;
    let bend = dead(strike.bend, 2.0).clamp(-40.0, 40.0) * err;
    let tempo = dead(strike.tempo, 0.35).clamp(-2.0, 2.0) * err;

    let feel = sit.lie.feel();
    let relief = 0.5 * sit.skill.recovery.clamp(0.0, 1.0);
    let keep = |v: f64| v + (1.0 - v) * relief;
    let mut l = sit.club.launch(strike.power * kind.top(), sit.skill.strength);
    let (tilt, more, turns) = kind.flight();
    (l.angle, l.spin) = (l.angle * tilt + more, l.spin * turns);
    // A driver off the deck is hard work.
    let deck = if sit.club == Club::Driver && sit.lie != Surface::Tee { 0.93 } else { 1.0 };
    let quality = match contact {
        Contact::Perfect => 1.012,
        Contact::Great => 1.0,
        Contact::Good => 0.985,
        Contact::Fair => 0.955,
        Contact::Poor => 0.90,
    };
    let lift = match contact {
        Contact::Perfect => 1.0,
        Contact::Great => 0.8,
        Contact::Good => 0.3,
        Contact::Fair => -0.6,
        Contact::Poor => -1.2,
    };
    l.speed *= 1.0 + BOOST * boost * lift;
    l.speed *= quality * keep(feel.speed) * deck * (1.0 - 0.05 * tempo.abs());
    l.spin *= keep(feel.spin) * (1.0 + 0.08 * tempo);
    l.angle += tempo * -1.6 + sit.stance.up * 0.8;

    let k = 0.6 + 0.8 * sit.skill.spin;
    l.angle += sit.intent.spin * 1.6 * k;
    l.spin *= 1.0 + sit.intent.spin * 0.22 * k;
    // A shaped shot starts on the other side of the line and comes back.
    let shape = sit.intent.shape.clamp(-1.0, 1.0);
    // So does a slanted swing, but it comes back too far, and more so past the usual slant.
    let over = dead(strike.line, WIDE).clamp(-25.0, 25.0) * err;
    l.direction = -shape * 3.4 * k + line * 1.3 * sit.assist.start() - sit.stance.side * 0.25;
    l.axis = shape * 9.5 * k - line * 4.6 - over * 1.5 + bend * 0.7 - sit.stance.side * 0.7;
    let spread = feel.spread * (1.0 - relief) * sit.assist.scale();
    l.direction += rng.normal() * (spread * 0.5 + wobble(sit.skill.control, contact) * 1.5) * sit.assist.loose();
    l.speed *= 1.0 + rng.normal() * spread * 0.008;

    l.angle = l.angle.clamp(3.0, 70.0);
    l.direction = l.direction.clamp(-40.0, 40.0);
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
            kind: ShotKind::Full,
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

    /// Words for people of the bot's three kinds: a beginner, a good and a very good player.
    #[test]
    fn perfect_is_a_word_worth_hearing() {
        let share = |form: f64| {
            let (mut r, loose) = (Rng::new(5), 1.0 - form);
            let mut n = [[0u32; 5]; 2];
            for _ in 0..40_000 {
                let (tempo, line, bend) = (r.normal() * 0.6 * loose, r.normal() * (0.8 + 4.5 * loose), r.normal() * 5.0 * loose);
                let s = Strike { power: 1.0, tempo, line, bend, boost: 0.0 };
                n[0][grade(&s) as usize] += 1;
                n[1][word(&s, grade(&s)) as usize] += 1;
            }
            n.map(|k| k.map(|v| v as f64 / 40_000.0))
        };
        let all = [0.0, 0.5, 0.8].map(share);
        std::println!("mishit, fair, good, great, perfect; ball and word: {all:.3?}");
        let [new, good, best] = all.map(|a| a[1][4]);
        assert!(new < 0.07 && (0.10..0.15).contains(&good) && (0.3..0.6).contains(&best), "{new:.3} {good:.3} {best:.3}");
    }

    /// How far full shots end beside the line, in yards, against what it was when all three missed alike.
    #[test]
    fn less_help_misses_wider_and_not_shorter() {
        // Relaxed, Standard, Expert of a beginner and a good player, then the carry of the beginner.
        let was = [
            (Club::Driver, [[5.8, 8.6, 10.3], [3.1, 4.8, 6.1]], [214.9, 212.4, 209.8]),
            (Club::Iron7, [[0.0, 7.0, 8.8], [0.0, 3.6, 4.8]], [0.0, 128.7, 127.5]),
        ];
        for (club, old, carried) in was {
            for (n, form) in [0.0, 0.5].into_iter().enumerate() {
                for (a, assist) in [Assist::Relaxed, Assist::Standard, Assist::Expert].into_iter().enumerate() {
                    let (mut r, loose) = (Rng::new(9), 1.0 - form);
                    let (mut off, mut carry) = (0.0, 0.0);
                    for _ in 0..1500 {
                        let (tempo, line, bend) =
                            (r.normal() * 0.6 * loose, r.normal() * (0.8 + 4.5 * loose), r.normal() * 5.0 * loose);
                        let lie = if club == Club::Driver { Surface::Tee } else { Surface::Fairway };
                        let sit = Situation { assist, lie, ..sit(club) };
                        let (l, _) = resolve(&Strike { power: 1.0, tempo, line, bend, boost: 0.0 }, &sit, &mut r);
                        let mut s = crate::Sim::new(glam::DVec3::ZERO, l, 0.0, crate::Air::default(), None);
                        s.finish(&crate::ground::Flat(Surface::Fairway));
                        (off, carry) = (off + s.ball.pos.x * s.ball.pos.x, carry + s.carry());
                    }
                    let (off, carry) = (libm::sqrt(off / 1500.0) / crate::units::YARD, carry / 1500.0 / crate::units::YARD);
                    std::println!("{club:?} {assist:?} form {form}: {off:.1} yd beside the line, was {:.1}", old[n][a]);
                    if old[n][a] == 0.0 {
                        continue;
                    }
                    let ratio = [1.0, 1.5, 2.0][a];
                    assert!((off / old[n][a] / ratio - 1.0).abs() < 0.12, "{:.2}, not {ratio}", off / old[n][a]);
                    assert!(n > 0 || (carry - carried[a]).abs() < 0.2, "carries {carry:.1}, not {}", carried[a]);
                }
            }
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
        assert!(l.direction > 0.5 && l.axis < -5.0);
    }

    /// Down to `depth`, still for `hold` seconds, up. `news` says whether a resting hand is heard of.
    fn held(depth: f64, hold: f64, hz: f64, news: bool) -> Strike {
        let mut g = Gesture::default();
        g.begin(Sample { t: 0.0, x: 0.0, y: 0.0 });
        for i in 0..(3.0 * hz) as usize {
            let t = i as f64 / hz + 0.0007;
            if t >= 0.6 && t < 0.6 + 1.0 / hz {
                g.feed(Sample { t: 0.6, x: 0.0, y: depth });
            }
            let y = if t < 0.6 {
                depth * t / 0.6
            } else if t < 0.6 + hold {
                if !news {
                    g.rest(t - 0.004);
                    continue;
                }
                depth - 0.01 * libm::sin(t * 40.0).abs()
            } else {
                depth * (1.0 - (t - 0.6 - hold) / 0.16)
            };
            if let Some(s) = g.feed(Sample { t, x: 0.0, y }) {
                return s;
            }
        }
        panic!("no swing");
    }

    #[test]
    fn a_boost_comes_to_those_who_wait() {
        for hz in [30.0, 60.0, 144.0, 1000.0] {
            for news in [false, true] {
                for depth in [1.0, 1.2] {
                    assert_eq!(held(depth, 0.25, hz, news).boost, 0.0, "{hz} {news}");
                    let s = held(depth, 0.7, hz, news);
                    assert!(s.boost == 1.0 && s.power > 0.98, "{hz} {news} {s:?}");
                    // The wait itself is no part of the way up.
                    assert!(hz < 60.0 || depth > 1.0 || s.tempo.abs() < 0.35, "{hz} {news} {s:?}");
                }
                assert_eq!(held(0.8, 0.7, hz, news).boost, 0.0, "only a full pull");
            }
        }
    }

    #[test]
    fn a_boost_pays_a_good_strike_and_costs_a_bad_one() {
        let hit = |line: f64, boost: f64| {
            let s = Strike { power: 1.0, line, boost, ..Default::default() };
            resolve(&s, &sit(Club::Driver), &mut Rng::new(4)).0
        };
        assert!(hit(0.0, 1.0).speed > hit(0.0, 0.0).speed * (1.0 + BOOST * 0.99));
        assert!(hit(9.0, 1.0).speed < hit(9.0, 0.0).speed);
        assert!(hit(5.0, 1.0).axis < hit(5.0, 0.0).axis * 1.5, "the same slant curves more");
        // Not for half swings.
        let half = |boost| resolve(&Strike { power: 0.6, boost, ..Default::default() }, &sit(Club::Iron7), &mut Rng::new(4)).0;
        assert_eq!(half(1.0), half(0.0));
    }

    /// The marks of players from before the boost and the spin in the air stay fair: a pull went on to
    /// 110 % then, and nothing gets further now.
    #[test]
    fn nothing_goes_further_than_before_the_boost() {
        use crate::{Air, Sim, ground::Flat};
        use glam::{DVec2, DVec3};
        let hard = Strike { power: 1.0, boost: 1.0, ..Default::default() };
        let far = |l: Launch, push: DVec2, at: usize| {
            let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
            s.twist = hard.spare();
            for _ in 0..at {
                s.step(&Flat(Surface::Fairway), &mut |_| {});
            }
            s.turn(push);
            s.finish(&Flat(Surface::Fairway));
            (s.carry(), s.total())
        };
        for club in &Club::ALL[..14] {
            let mut q = sit(*club);
            q.skill = Skill { strength: 1.1, control: 1.0, spin: 1.0, recovery: 1.0, putting: 1.0 };
            q.lie = Surface::Tee;
            let (mut old, mut new) = ((0.0f64, 0.0f64, 0.0f64), (0.0f64, 0.0f64, 0.0f64));
            for spin in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                q.intent.spin = spin;
                let best = |a: &mut (f64, f64, f64), l: Launch, push, at| {
                    let (c, t) = far(l, push, at);
                    *a = (a.0.max(l.speed), a.1.max(c), a.2.max(t));
                };
                let clean = resolve(&Strike { power: 1.0, ..Default::default() }, &q, &mut Rng::new(1)).0;
                // What a pull of 110 % gave, a great strike.
                let k = 1.1 / 1.012;
                best(&mut old, Launch { speed: clean.speed * k, ..clean }, DVec2::ZERO, 0);
                let l = resolve(&hard, &q, &mut Rng::new(1)).0;
                for push in [DVec2::ZERO, DVec2::Y, DVec2::NEG_Y] {
                    for at in [30, 400, 900] {
                        best(&mut new, l, push, at);
                    }
                }
            }
            assert!(new.0 <= old.0 && new.1 <= old.1 && new.2 <= old.2, "{club:?}: {new:.1?}, before {old:.1?}");
        }
    }

    #[test]
    fn each_kind_of_shot_flies_its_own_way() {
        use crate::{Air, Sim, ground::Flat};
        let fly = |club, kind| {
            let mut q = sit(club);
            (q.kind, q.skill.control) = (kind, 1.0);
            let l = resolve(&Strike { power: 1.0, ..Default::default() }, &q, &mut Rng::new(1)).0;
            let mut s = Sim::new(glam::DVec3::ZERO, l, 0.0, Air::default(), None);
            s.finish(&Flat(Surface::Fairway));
            (s.carry(), s.total() - s.carry(), s.apex)
        };
        let (full, punch) = (fly(Club::Iron6, ShotKind::Full), fly(Club::Iron6, ShotKind::Punch));
        assert!(punch.2 < full.2 * 0.55 && punch.0 > full.0 * 0.65 && punch.1 > full.1, "{full:?} {punch:?}");
        let [full, pitch, chip, flop] =
            [ShotKind::Full, ShotKind::Pitch, ShotKind::Chip, ShotKind::Flop].map(|k| fly(Club::Sand, k));
        assert!(pitch.0 < full.0 * 0.75 && chip.0 < pitch.0 * 0.7, "{full:?} {pitch:?} {chip:?}");
        assert!(chip.1 / chip.0 > pitch.1 / pitch.0 && chip.2 < pitch.2 * 0.5, "a chip runs: {pitch:?} {chip:?}");
        assert!(flop.2 > pitch.2 && flop.1 < 1.5, "a flop stops: {flop:?}");
        // Every club has a full swing, and nothing it cannot do.
        for club in Club::ALL {
            let mut k = ShotKind::Full;
            for _ in 0..6 {
                k = k.next(club);
                assert!(k.fits(club));
            }
            assert_eq!(ShotKind::Flop.with(Club::Driver), ShotKind::Full);
        }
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
                boost: r.range(-1.0, 2.0),
            };
            let mut q = sit(Club::ALL[r.below(15)]);
            q.lie = Surface::ALL[r.below(12)];
            q.stance = Stance { up: r.range(-20.0, 20.0), side: r.range(-20.0, 20.0) };
            let (l, _) = resolve(&s, &q, &mut r);
            assert!(l.plausible(), "{l:?}");
        }
    }
}
