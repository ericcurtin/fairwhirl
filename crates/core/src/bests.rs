// SPDX-License-Identifier: Apache-2.0
//! Personal bests: every hole, every course, every club.
//!
//! Play on screen and play with a launch monitor keep separate books, and
//! scores are kept for each putting rule, so a comparison is always fair.
//! Every mark that changes comes back as a [`Feat`], never only the last one.

use crate::{
    Club,
    round::{Card, PuttRule, Putting, Tees},
    swing::Assist,
    units::Units,
};
use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use serde::{Deserialize, Serialize};

/// Shots to the green count for "closest to the pin" from this far, metres.
pub const APPROACH: f64 = 30.0;

/// Where and how something was played.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub course: String,
    /// From 0.
    pub hole: u32,
    pub rule: PuttRule,
    pub sensor: bool,
    /// Off for practice, guests and anything after a mulligan.
    pub counts: bool,
    /// The most swing help there was in this round. None with real clubs.
    #[serde(default)]
    pub help: Option<Assist>,
}

/// The name a rule's scores are kept under.
pub fn rule_key(r: PuttRule) -> String {
    let base = match r.putting {
        Putting::None if r.measured() => format!("none{}-{}", r.one(), r.two()),
        Putting::None => "none".into(),
        Putting::AlwaysOne => "one".into(),
        Putting::AlwaysTwo => "two".into(),
        Putting::Gimme(d) => format!("gimme{d}"),
        Putting::OnScreen => "screen".to_string(),
        Putting::Real => "real".into(),
        Putting::Own => "own".into(),
    };
    let base = if r.chip && r.putting.added() { base + "+chip" } else { base };
    // Where the green begins matters only when it ends the hole.
    let base = if r.fringe && r.putting != Putting::OnScreen && r.putting != Putting::Real { base + "+fringe" } else { base };
    match r.tees {
        Tees::Back => base,
        Tees::Middle => base + "@middle",
        Tees::Front => base + "@front",
    }
}

/// The same in words.
pub fn rule_name(key: &str, u: Units) -> String {
    let (key, tees) = key.split_once('@').map_or((key, ""), |k| (k.0, k.1));
    let (base, fringe) = key.strip_suffix("+fringe").map_or((key, false), |b| (b, true));
    let (base, chip) = base.strip_suffix("+chip").map_or((base, false), |b| (b, true));
    let known = Putting::CHOICES.iter().find(|p| rule_key(PuttRule { putting: **p, ..Default::default() }) == base);
    let far = |s: &str| s.parse().map_or(String::new(), |d| u.putt(d));
    let mut out = match (known, base.strip_prefix("gimme"), base.strip_prefix("none").and_then(|d| d.split_once('-'))) {
        (Some(p), ..) => p.label().to_string(),
        (_, Some(d), _) => format!("{} inside {}", Putting::Gimme(0.0).label(), far(d)),
        (_, _, Some((one, two))) => format!("{} inside {} and {}", Putting::None.label(), far(one), far(two)),
        _ => base.to_string(),
    };
    if chip {
        out += " and a chip";
    }
    if fringe {
        out += ", from the fringe";
    }
    if !tees.is_empty() {
        out += &format!(", {tees} tees");
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    HoleScore,
    HoleDrive,
    HolePin,
    Drive,
    Carry(Club),
    /// With a real club that nobody is sure of.
    AnyCarry,
    BallSpeed,
    Pin,
    HoleOut,
    /// Pars or better in a row.
    Pars,
    /// Birdies or better in one round.
    Birdies,
    Front,
    Back,
    Course,
}

/// How much fuss a feat deserves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Short,
    Big,
    Biggest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Nothing to compare with yet.
    First,
    Matched,
    Beat,
}

/// A mark that was set, matched or beaten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feat {
    pub what: What,
    pub kind: Kind,
    /// From 1.
    pub hole: u32,
    pub new: f64,
    pub old: Option<f64>,
}

impl What {
    pub fn lower_is_better(self) -> bool {
        matches!(self, What::HoleScore | What::HolePin | What::Pin | What::Front | What::Back | What::Course)
    }
    /// Strokes under one putting rule.
    pub fn is_score(self) -> bool {
        matches!(self, What::HoleScore | What::Front | What::Back | What::Course)
    }
    pub fn size(self) -> Size {
        match self {
            What::Carry(_) | What::AnyCarry | What::BallSpeed => Size::Short,
            What::Course => Size::Biggest,
            _ => Size::Big,
        }
    }
    pub fn name(self, hole: u32) -> String {
        match self {
            What::HoleScore => format!("New best on hole {hole}"),
            What::HoleDrive => format!("Longest drive on hole {hole}"),
            What::HolePin => format!("Closest on hole {hole}"),
            What::Drive => "Longest drive".into(),
            What::Carry(c) => format!("Longest carry, {}", c.name().to_lowercase()),
            What::AnyCarry => "Longest carry".into(),
            What::BallSpeed => "Fastest ball".into(),
            What::Pin => "Closest to the pin".into(),
            What::HoleOut => "Longest hole-out".into(),
            What::Pars => "Pars or better in a row".into(),
            What::Birdies => "Birdies in a round".into(),
            What::Front => "Best front nine".into(),
            What::Back => "Best back nine".into(),
            What::Course => "Course record".into(),
        }
    }
    /// A mark in the player's units. `fine` adds a decimal.
    pub fn value(self, v: f64, u: Units, fine: bool) -> String {
        match self {
            What::HoleDrive | What::Drive | What::Carry(_) | What::AnyCarry | What::HoleOut => {
                if fine {
                    format!("{:.1} {}", u.distance(v), u.short())
                } else {
                    format!("{:.0} {}", u.distance(v), u.short())
                }
            }
            What::HolePin | What::Pin if v < 0.005 => "in the hole".into(),
            What::HolePin | What::Pin if fine => {
                if u == Units::Yards {
                    format!("{:.1} in", v / 0.0254)
                } else {
                    format!("{:.0} cm", v * 100.0)
                }
            }
            // Close enough that inches matter.
            What::HolePin | What::Pin if u == Units::Yards && v < 9.0 => {
                let inches = libm::round(v / 0.0254) as u32;
                format!("{} ft {} in", inches / 12, inches % 12)
            }
            What::HolePin | What::Pin if v < 9.0 => format!("{v:.2} m"),
            What::HolePin | What::Pin => u.putt(v),
            What::BallSpeed if fine => {
                let s = u.speed(1.0);
                let unit = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ').to_string();
                let k = if u == Units::Yards { crate::units::MPH } else { 1.0 };
                format!("{:.1} {unit}", v / k)
            }
            What::BallSpeed => u.speed(v),
            _ => format!("{v:.0}"),
        }
    }
}

impl Feat {
    /// What was done, the new mark and the old one.
    pub fn words(&self, u: Units) -> (String, String, Option<String>) {
        let show = |v, fine| self.what.value(v, u, fine);
        let fine = self.old.is_some_and(|o| o != self.new && show(o, false) == show(self.new, false));
        (self.what.name(self.hole), show(self.new, fine), self.old.map(|o| show(o, fine)))
    }
    /// "Longest drive: 262 yd, was 255 yd".
    pub fn line(&self, u: Units) -> String {
        let (name, new, old) = self.words(u);
        match (self.kind, old) {
            (Kind::Beat, Some(o)) => format!("{name}: {new}, was {o}"),
            (Kind::Matched, _) => format!("{name}: {new}, matched your best"),
            _ => format!("{name}: {new}, first mark"),
        }
    }
}

/// Adds feats to a list, so each mark appears once with its first old and last new value.
pub fn gather(list: &mut Vec<Feat>, more: impl IntoIterator<Item = Feat>) {
    for f in more {
        let same = list.iter_mut().find(|x| {
            x.what == f.what && (x.hole == f.hole || !matches!(x.what, What::HoleScore | What::HoleDrive | What::HolePin))
        });
        match same {
            Some(x) if f.kind == Kind::Beat => {
                x.new = f.new;
                if x.kind == Kind::Matched {
                    (x.kind, x.old) = (f.kind, f.old);
                }
            }
            Some(_) => {}
            None => list.push(f),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoleMarks {
    /// Fewest strokes for each putting rule.
    pub score: BTreeMap<String, u32>,
    /// Metres.
    pub drive: Option<f64>,
    pub pin: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CourseMarks {
    /// By hole, from 0.
    pub holes: BTreeMap<u32, HoleMarks>,
    /// Strokes for each putting rule.
    pub round: BTreeMap<String, u32>,
    pub front: BTreeMap<String, u32>,
    pub back: BTreeMap<String, u32>,
    /// The best round hole by hole from the first tee, to tell who is on pace.
    pub pace: BTreeMap<String, Vec<u32>>,
    /// The swing help of each best score, by what it is and the rule.
    pub help: BTreeMap<String, Assist>,
}

impl CourseMarks {
    /// The swing help of the best score for a whole round, a nine or a hole. Nobody knows it of older ones.
    pub fn helped(&self, what: What, hole: u32, rule: &str) -> Option<Assist> {
        self.help.get(&help_key(what, hole, rule)).copied()
    }
    fn note(&mut self, new: bool, what: What, at: &Scene) {
        if new {
            let key = help_key(what, at.hole, &rule_key(at.rule));
            match at.help {
                Some(h) => _ = self.help.insert(key, h),
                None => _ = self.help.remove(&key),
            }
        }
    }
}

fn help_key(what: What, hole: u32, rule: &str) -> String {
    if what == What::HoleScore { format!("{hole} {rule}") } else { format!("{what:?} {rule}") }
}

/// Something that grows until it breaks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub now: u32,
    pub best: u32,
    /// The best before this run began.
    before: u32,
    told: bool,
    /// The round it belongs to, for counts within a round.
    round: u64,
}

impl Run {
    /// `Some(old)` the first time this run passes an earlier one.
    fn grow(&mut self) -> Option<u32> {
        self.now += 1;
        self.best = self.best.max(self.now);
        let news = self.before > 1 && self.now > self.before && !self.told;
        self.told |= news;
        news.then_some(self.before)
    }
    fn stop(&mut self) {
        (self.now, self.before, self.told) = (0, self.best, false);
    }
}

/// One book: play on screen, or play with real clubs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub courses: BTreeMap<String, CourseMarks>,
    pub drive: Option<f64>,
    pub carry: BTreeMap<Club, f64>,
    /// The longest measured one, whatever the club was.
    pub any_carry: Option<f64>,
    /// m/s.
    pub ball_speed: Option<f64>,
    pub pin: Option<f64>,
    pub hole_out: Option<f64>,
    /// For each putting rule.
    pub pars: BTreeMap<String, Run>,
    pub birdies: BTreeMap<String, Run>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bests {
    pub screen: Marks,
    pub sensor: Marks,
    /// Scores and closest shots on screen from before a ball could be turned in the air. Nothing is compared with them.
    pub before: Option<Marks>,
    /// The book on screen began with the spin in the air, or began again.
    #[serde(default = "no")]
    pub air: bool,
}

fn no() -> bool {
    false
}

impl Default for Bests {
    fn default() -> Self {
        Self { screen: Marks::default(), sensor: Marks::default(), before: None, air: true }
    }
}

/// Takes `v` if it is better than what is there, and says how it went.
fn take(slot: &mut Option<f64>, v: f64, what: What, hole: u32, out: &mut Vec<Feat>) {
    let old = *slot;
    let kind = match old {
        None => Kind::First,
        Some(o) if what.is_score() && o == v => Kind::Matched,
        // A hair more is not worth a word.
        Some(o) if (if what.lower_is_better() { o - v } else { v - o }) > 0.02 => Kind::Beat,
        _ => return,
    };
    if kind != Kind::Matched {
        *slot = Some(v);
    }
    out.push(Feat { what, kind, hole, new: v, old });
}

fn take_score(map: &mut BTreeMap<String, u32>, key: &str, v: u32, what: What, hole: u32, out: &mut Vec<Feat>) -> bool {
    let mut slot = map.get(key).map(|x| *x as f64);
    let old = slot;
    take(&mut slot, v as f64, what, hole, out);
    map.insert(key.into(), slot.unwrap_or(v as f64) as u32);
    slot != old
}

/// The parts of a shot that marks are made of, metres and m/s.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// `None` for a real club that nobody is sure of.
    pub club: Option<Club>,
    pub carry: f64,
    pub total: f64,
    /// Distance to the pin before and after.
    pub before: f64,
    pub left: f64,
    pub from_tee: bool,
    pub par: u32,
    /// Came to rest in play, or in the hole.
    pub in_play: bool,
    pub on_green: bool,
    pub holed: bool,
}

impl Bests {
    pub fn book(&self, sensor: bool) -> &Marks {
        if sensor { &self.sensor } else { &self.screen }
    }
    pub fn book_mut(&mut self, sensor: bool) -> &mut Marks {
        if sensor { &mut self.sensor } else { &mut self.screen }
    }

    /// Spin in the air saves strokes, so a book from before it puts its scores and closest shots aside. Drives, carries
    /// and speeds stay: nothing goes further than it did.
    pub fn renew(&mut self) {
        use core::mem::take;
        if self.air {
            return;
        }
        self.air = true;
        let s = &mut self.screen;
        let mut old = Marks { pin: s.pin.take(), pars: take(&mut s.pars), birdies: take(&mut s.birdies), ..Marks::default() };
        for (id, c) in &mut s.courses {
            let mut o = CourseMarks {
                holes: BTreeMap::new(),
                round: take(&mut c.round),
                front: take(&mut c.front),
                back: take(&mut c.back),
                pace: take(&mut c.pace),
                help: take(&mut c.help),
            };
            for (i, h) in &mut c.holes {
                let was = HoleMarks { score: take(&mut h.score), drive: None, pin: h.pin.take() };
                if was != HoleMarks::default() {
                    o.holes.insert(*i, was);
                }
            }
            c.holes.retain(|_, h| *h != HoleMarks::default());
            if o != CourseMarks::default() {
                old.courses.insert(id.clone(), o);
            }
        }
        s.courses.retain(|_, c| *c != CourseMarks::default());
        self.before = (old != Marks::default()).then_some(old);
    }

    /// The club has met the ball: only its speed is certain.
    pub fn struck(&mut self, at: &Scene, club: Club, speed: f64) -> Vec<Feat> {
        let mut out = Vec::new();
        if at.counts && club != Club::Putter {
            take(&mut self.book_mut(at.sensor).ball_speed, speed, What::BallSpeed, at.hole + 1, &mut out);
        }
        out
    }

    /// The ball has stopped.
    pub fn stopped(&mut self, at: &Scene, h: &Hit) -> Vec<Feat> {
        let mut out = Vec::new();
        if !at.counts || !h.in_play || h.club == Some(Club::Putter) {
            return out;
        }
        let n = at.hole + 1;
        let b = self.book_mut(at.sensor);
        if h.from_tee && h.par > 3 {
            take(&mut b.drive, h.total, What::Drive, n, &mut out);
        }
        let hole = b.courses.entry(at.course.clone()).or_default().holes.entry(at.hole).or_default();
        if h.from_tee && h.par > 3 {
            take(&mut hole.drive, h.total, What::HoleDrive, n, &mut out);
        }
        let near = h.before > APPROACH && (h.on_green || h.holed);
        if near {
            take(&mut hole.pin, h.left, What::HolePin, n, &mut out);
            take(&mut b.pin, h.left, What::Pin, n, &mut out);
        }
        if h.holed {
            take(&mut b.hole_out, h.total, What::HoleOut, n, &mut out);
        }
        if at.sensor && h.carry > LEAST_CARRY {
            // With a known club its own mark is the one to speak of.
            let mut any = Vec::new();
            take(&mut b.any_carry, h.carry, What::AnyCarry, n, &mut any);
            out.extend(any.into_iter().filter(|_| h.club.is_none()));
        }
        if let Some(club) = h.club {
            out.extend(b.carried(club, h.carry, n));
        }
        out
    }

    /// A hole has ended with a score.
    pub fn hole(&mut self, at: &Scene, score: u32, par: u32, round: u64) -> Vec<Feat> {
        let mut out = Vec::new();
        if !at.counts {
            return out;
        }
        let (n, key) = (at.hole + 1, rule_key(at.rule));
        let b = self.book_mut(at.sensor);
        let marks = &mut b.courses.entry(at.course.clone()).or_default().holes.entry(at.hole).or_default().score;
        let new = take_score(marks, &key, score, What::HoleScore, n, &mut out);
        b.courses.entry(at.course.clone()).or_default().note(new, What::HoleScore, at);
        let run = b.pars.entry(key.clone()).or_default();
        let beat = |what, old: Option<u32>, now: u32| {
            old.map(|o| Feat { what, kind: Kind::Beat, hole: n, new: now as f64, old: Some(o as f64) })
        };
        if score <= par {
            let old = run.grow();
            out.extend(beat(What::Pars, old, run.now));
        } else {
            run.stop();
        }
        let run = b.birdies.entry(key).or_default();
        if run.round != round {
            run.stop();
            run.round = round;
        }
        if score < par {
            let old = run.grow();
            out.extend(beat(What::Birdies, old, run.now));
        }
        out
    }

    /// Nine holes played in one round, all under one rule.
    pub fn nine(&mut self, at: &Scene, back: bool, score: u32) -> Vec<Feat> {
        let mut out = Vec::new();
        if at.counts {
            let c = self.book_mut(at.sensor).courses.entry(at.course.clone()).or_default();
            let (map, what) = if back { (&mut c.back, What::Back) } else { (&mut c.front, What::Front) };
            let new = take_score(map, &rule_key(at.rule), score, what, at.hole + 1, &mut out);
            c.note(new, what, at);
        }
        out
    }

    /// A whole course played in one round, all under one rule. `by_hole` is in the order of the course.
    pub fn round(&mut self, at: &Scene, by_hole: &[u32]) -> Vec<Feat> {
        let mut out = Vec::new();
        if at.counts {
            let key = rule_key(at.rule);
            let c = self.book_mut(at.sensor).courses.entry(at.course.clone()).or_default();
            if take_score(&mut c.round, &key, by_hole.iter().sum(), What::Course, at.hole + 1, &mut out) {
                c.pace.insert(key, by_hole.to_vec());
                c.note(true, What::Course, at);
            }
        }
        out
    }

    /// Fills the book from a round kept by an older version, without a word.
    pub fn adopt(&mut self, course: &str, pars: &[u32], card: &Card, sensor: bool) {
        let h = &card.holes;
        // Only a whole round from the first tee under one rule tells which hole is which.
        let fits =
            h.len() == pars.len() && h.iter().zip(pars).all(|(h, p)| h.par == *p) && h.iter().all(|x| x.putting == h[0].putting);
        if !fits || h.is_empty() {
            return;
        }
        let rule = PuttRule { putting: h[0].putting, fringe: false, ..Default::default() };
        let at = |i: usize| Scene { course: course.into(), hole: i as u32, rule, sensor, counts: true, help: None };
        let all: Vec<u32> = h.iter().map(|x| x.score).collect();
        for (i, s) in all.iter().enumerate() {
            let c = self.book_mut(sensor).courses.entry(course.into()).or_default();
            take_score(&mut c.holes.entry(i as u32).or_default().score, &rule_key(rule), *s, What::HoleScore, 0, &mut vec![]);
        }
        if all.len() == 18 {
            self.nine(&at(8), false, all[..9].iter().sum());
            self.nine(&at(17), true, all[9..].iter().sum());
        }
        self.round(&at(all.len() - 1), &all);
    }
}

/// Shorter than this is no carry to speak of, metres.
const LEAST_CARRY: f64 = 5.0;

impl Marks {
    /// A carry with a club that is certain.
    pub fn carried(&mut self, club: Club, carry: f64, hole: u32) -> Option<Feat> {
        if carry <= LEAST_CARRY {
            return None;
        }
        let (mut slot, mut out) = (self.carry.get(&club).copied(), Vec::new());
        take(&mut slot, carry, What::Carry(club), hole, &mut out);
        self.carry.extend(slot.map(|v| (club, v)));
        out.pop()
    }
    pub fn hole(&self, course: &str, hole: u32) -> Option<&HoleMarks> {
        self.courses.get(course)?.holes.get(&hole)
    }
    /// Strokes the best round had taken after this many holes from the first tee, and its total.
    pub fn pace(&self, course: &str, rule: PuttRule, holes: usize) -> Option<(u32, u32)> {
        let v = self.courses.get(course)?.pace.get(&rule_key(rule))?;
        (holes <= v.len()).then(|| (v[..holes].iter().sum(), v.iter().sum()))
    }
    /// The value behind a feat, to hold one player against another.
    pub fn mark(&self, course: &str, rule: PuttRule, what: What, hole: u32) -> Option<f64> {
        let key = rule_key(rule);
        let c = self.courses.get(course);
        let h = || self.hole(course, hole);
        let score = |m: &BTreeMap<String, u32>| m.get(&key).map(|v| *v as f64);
        match what {
            What::HoleScore => score(&h()?.score),
            What::HoleDrive => h()?.drive,
            What::HolePin => h()?.pin,
            What::Drive => self.drive,
            What::Carry(c) => self.carry.get(&c).copied(),
            What::AnyCarry => self.any_carry,
            What::BallSpeed => self.ball_speed,
            What::Pin => self.pin,
            What::HoleOut => self.hole_out,
            What::Pars => self.pars.get(&key).map(|r| r.best as f64),
            What::Birdies => self.birdies.get(&key).map(|r| r.best as f64),
            What::Front => score(&c?.front),
            What::Back => score(&c?.back),
            What::Course => score(&c?.round),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_keeps_the_help_it_was_made_with() {
        let mut b = Bests::default();
        let with = |help| Scene { help: Some(help), ..at(3) };
        let rule = rule_key(at(3).rule);
        let help = |b: &Bests| b.screen.courses["c"].helped(What::HoleScore, 3, &rule);
        b.hole(&with(Assist::Relaxed), 5, 4, 1);
        assert_eq!(help(&b), Some(Assist::Relaxed));
        b.hole(&with(Assist::Expert), 5, 4, 2);
        assert_eq!(help(&b), Some(Assist::Relaxed), "the same score again is no new one");
        b.hole(&with(Assist::Standard), 4, 4, 3);
        assert_eq!(help(&b), Some(Assist::Standard));
        b.round(&with(Assist::Expert), &[4; 18]);
        assert_eq!(b.screen.courses["c"].helped(What::Course, 0, &rule), Some(Assist::Expert));
        // A book from before knows of none.
        let text = r#"{"round":{"screen":80}}"#;
        assert!(serde_json::from_str::<CourseMarks>(text).is_ok_and(|c| c.help.is_empty()));
    }

    fn at(hole: u32) -> Scene {
        Scene { course: "c".into(), hole, rule: PuttRule::default(), sensor: false, counts: true, help: None }
    }
    fn drive(total: f64) -> Hit {
        Hit {
            club: Some(Club::Driver),
            carry: total * 0.93,
            total,
            before: 350.0,
            left: 350.0 - total,
            from_tee: true,
            par: 4,
            in_play: true,
            on_green: false,
            holed: false,
        }
    }
    fn kinds(f: &[Feat]) -> Vec<(What, Kind)> {
        f.iter().map(|x| (x.what, x.kind)).collect()
    }

    #[test]
    fn the_first_mark_is_quiet_and_the_second_beats_it() {
        let mut b = Bests::default();
        let f = b.stopped(&at(6), &drive(230.0));
        assert!(f.len() == 3 && f.iter().all(|x| x.kind == Kind::First && x.old.is_none()));
        assert!(b.stopped(&at(6), &drive(220.0)).is_empty(), "shorter says nothing");
        let f = b.stopped(&at(6), &drive(240.0));
        assert_eq!(
            kinds(&f),
            [(What::Drive, Kind::Beat), (What::HoleDrive, Kind::Beat), (What::Carry(Club::Driver), Kind::Beat)]
        );
        assert_eq!(f[0].line(Units::Metres), "Longest drive: 240 m, was 230 m");
        assert_eq!(f[0].line(Units::Yards), "Longest drive: 262 yd, was 252 yd");
        // Another hole has its own first mark, while the overall one is beaten.
        let f = b.stopped(&at(2), &drive(245.0));
        assert_eq!(f.iter().find(|x| x.what == What::HoleDrive).unwrap().kind, Kind::First);
        assert_eq!(f.iter().find(|x| x.what == What::Drive).unwrap().kind, Kind::Beat);
    }

    #[test]
    fn a_drive_must_be_from_the_tee_of_a_longer_hole_and_stay_in_play() {
        let mut b = Bests::default();
        for h in [Hit { par: 3, ..drive(200.0) }, Hit { from_tee: false, ..drive(200.0) }, Hit { in_play: false, ..drive(200.0) }]
        {
            assert!(!b.stopped(&at(0), &h).iter().any(|f| matches!(f.what, What::Drive | What::HoleDrive)));
        }
        assert_eq!((b.screen.drive, b.screen.courses["c"].holes[&0].drive), (None, None));
    }

    #[test]
    fn scores_match_beat_and_stay_apart_by_rule_and_book() {
        let mut b = Bests::default();
        assert_eq!(b.hole(&at(6), 4, 4, 1)[0].kind, Kind::First);
        assert_eq!(b.hole(&at(6), 4, 4, 2)[0].kind, Kind::Matched);
        assert!(b.hole(&at(6), 6, 4, 3).is_empty());
        let f = b.hole(&at(6), 3, 4, 4);
        assert_eq!(f[0].line(Units::Yards), "New best on hole 7: 3, was 4");
        let screen = Scene { rule: PuttRule { putting: Putting::OnScreen, fringe: false, ..Default::default() }, ..at(6) };
        assert_eq!(b.hole(&screen, 5, 4, 5)[0].kind, Kind::First, "another putting rule");
        assert_eq!(b.hole(&Scene { sensor: true, ..at(6) }, 5, 4, 6)[0].kind, Kind::First, "another book");
        assert_eq!(b.screen.hole("c", 6).unwrap().score["none"], 3);
    }

    #[test]
    fn what_does_not_count_changes_nothing() {
        let mut b = Bests::default();
        let no = Scene { counts: false, ..at(0) };
        assert!(b.struck(&no, Club::Driver, 80.0).is_empty() && b.stopped(&no, &drive(300.0)).is_empty());
        assert!(b.hole(&no, 1, 4, 1).is_empty() && b.nine(&no, false, 20).is_empty() && b.round(&no, &[1; 18]).is_empty());
        assert_eq!(b, Bests::default());
        assert!(b.struck(&at(0), Club::Putter, 80.0).is_empty());
    }

    #[test]
    fn close_to_the_pin_needs_a_real_approach() {
        let mut b = Bests::default();
        let shot = |before, left| Hit { before, left, on_green: true, from_tee: false, club: Some(Club::Iron7), ..drive(120.0) };
        assert!(!b.stopped(&at(1), &shot(12.0, 0.2)).iter().any(|f| f.what == What::Pin), "a chip is not an approach");
        b.stopped(&at(1), &shot(120.0, 3.0));
        let f = b.stopped(&at(1), &shot(120.0, 1.0));
        assert_eq!(f.iter().filter(|f| matches!(f.what, What::Pin | What::HolePin) && f.kind == Kind::Beat).count(), 2);
        let f = b.stopped(&at(1), &Hit { holed: true, on_green: false, ..shot(120.0, 0.0) });
        assert!(f.iter().any(|f| f.what == What::HoleOut) && f.iter().any(|f| f.line(Units::Yards).contains("in the hole")));
    }

    #[test]
    fn runs_speak_once_and_only_when_there_was_one_before() {
        let mut b = Bests::default();
        let mut said = Vec::new();
        for (i, s) in [4, 4, 4, 5, 4, 4, 4, 4, 4, 6].iter().enumerate() {
            for f in b.hole(&at(i as u32), *s, 4, 1) {
                if f.what == What::Pars {
                    said.push((i, f.new, f.old));
                }
            }
        }
        assert_eq!(said, [(7, 4.0, Some(3.0))]);
        assert_eq!(b.screen.pars["none"].best, 5);
        // Birdies start again in every round.
        let mut b = Bests::default();
        let mut round = |r, n: u32| {
            (0..18)
                .flat_map(|i| b.hole(&at(i), if i < n { 3 } else { 4 }, 4, r))
                .filter(|f| f.what == What::Birdies)
                .collect::<Vec<_>>()
        };
        assert!(round(1, 2).is_empty() && round(2, 2).is_empty());
        let f = round(3, 5);
        assert_eq!((f.len(), f[0].new, f[0].old), (1, 3.0, Some(2.0)));
        assert_eq!(b.screen.birdies["none"].best, 5);
    }

    #[test]
    fn rounds_nines_and_pace() {
        let mut b = Bests::default();
        assert_eq!(b.round(&at(17), &[4; 18])[0].kind, Kind::First);
        assert_eq!(b.screen.pace("c", PuttRule::default(), 12), Some((48, 72)));
        let mut best = [4; 18];
        best[3] = 3;
        let f = b.round(&at(17), &best);
        assert_eq!(f[0].line(Units::Yards), "Course record: 71, was 72");
        assert_eq!((f[0].what.size(), b.screen.pace("c", PuttRule::default(), 4)), (Size::Biggest, Some((15, 71))));
        b.nine(&at(8), false, 36);
        assert_eq!(b.nine(&at(8), false, 35)[0].line(Units::Yards), "Best front nine: 35, was 36");
    }

    #[test]
    fn nine_holes_can_be_the_whole_course() {
        let mut b = Bests::default();
        assert_eq!(b.round(&at(8), &[4; 9])[0].kind, Kind::First);
        assert_eq!(b.screen.pace("c", PuttRule::default(), 6), Some((24, 36)));
        let mut best = [4; 9];
        best[3] = 3;
        assert_eq!(b.round(&at(8), &best)[0].line(Units::Yards), "Course record: 35, was 36");
    }

    #[test]
    fn many_at_once_are_all_kept() {
        let mut b = Bests::default();
        let mut all = Vec::new();
        for t in [200.0, 210.0, 220.0] {
            gather(&mut all, b.stopped(&at(0), &drive(t)).into_iter().filter(|f| f.kind == Kind::Beat));
        }
        assert_eq!(all.len(), 3);
        let d = all.iter().find(|f| f.what == What::Drive).unwrap();
        assert_eq!((d.old, d.new), (Some(200.0), 220.0));
    }

    #[test]
    fn close_marks_show_a_decimal() {
        let f = Feat { what: What::Drive, kind: Kind::Beat, hole: 1, new: 230.3, old: Some(230.1) };
        assert_eq!(f.line(Units::Metres), "Longest drive: 230.3 m, was 230.1 m");
        let f = Feat { what: What::BallSpeed, kind: Kind::Beat, hole: 1, new: 67.2, old: Some(67.1) };
        assert_eq!(f.line(Units::Yards), "Fastest ball: 150.3 mph, was 150.1 mph");
    }

    #[test]
    fn old_rounds_fill_the_book() {
        use crate::round::HoleResult;
        let hole = |s| HoleResult { par: 4, score: s, putts: 1, penalties: 0, gir: true, fairway: None, putting: Putting::None };
        let mut b = Bests::default();
        b.adopt("c", &[4; 18], &Card { holes: (0..18).map(|i| hole(3 + i % 3)).collect() }, false);
        b.adopt("c", &[4; 18], &Card { holes: vec![hole(4); 9] }, false);
        assert_eq!((b.screen.courses["c"].round["none"], b.screen.hole("c", 0).unwrap().score["none"]), (72, 3));
        assert_eq!(b.hole(&at(0), 2, 4, 9)[0].old, Some(3.0));
    }

    #[test]
    fn a_book_from_before_the_spin_in_the_air_begins_again() {
        let mut b = Bests::default();
        let near = Hit { before: 120.0, left: 1.5, on_green: true, from_tee: false, ..drive(119.0) };
        for sensor in [false, true] {
            let at = |hole| Scene { sensor, ..at(hole) };
            b.struck(&at(0), Club::Driver, 70.0);
            b.stopped(&at(0), &drive(240.0));
            b.stopped(&at(1), &near);
            for i in 0..18 {
                b.hole(&at(i), 3, 4, 1);
            }
            b.nine(&at(8), false, 27);
            b.round(&at(17), &[3; 18]);
        }
        // As an older version wrote it.
        let mut text = serde_json::to_value(&b).unwrap();
        text.as_object_mut().unwrap().retain(|k, _| k == "screen" || k == "sensor");
        let mut now: Bests = serde_json::from_value(text).unwrap();
        assert!(!now.air && now.screen == b.screen);
        now.renew();
        assert_eq!(now.sensor, b.sensor, "real clubs keep everything");
        let (s, o) = (&now.screen, now.before.clone().unwrap());
        assert_eq!((s.drive, s.ball_speed, s.carry.len()), (Some(240.0), Some(70.0), 1));
        assert_eq!((s.hole("c", 0).unwrap().drive, s.pin, s.courses["c"].round.len()), (Some(240.0), None, 0));
        assert_eq!((o.pin, o.drive, o.courses["c"].round["none"], o.courses["c"].front["none"]), (Some(1.5), None, 54, 27));
        assert_eq!((o.hole("c", 1).unwrap().pin, o.hole("c", 17).unwrap().score["none"]), (Some(1.5), 3));
        assert_eq!((o.pars["none"].best, o.pace("c", PuttRule::default(), 9)), (18, Some((27, 54))));
        // The first score is a quiet first mark, and a second start changes nothing.
        assert_eq!(kinds(&now.hole(&at(0), 5, 4, 2)), [(What::HoleScore, Kind::First)]);
        assert_eq!(kinds(&now.stopped(&at(0), &drive(250.0)))[0], (What::Drive, Kind::Beat));
        let mut again = now.clone();
        again.renew();
        assert_eq!(again, now);
        // A new player has nothing to put aside.
        let mut new = Bests::default();
        new.renew();
        assert_eq!(new, Bests::default());
    }

    #[test]
    fn each_tee_keeps_its_own_scores() {
        let mut b = Bests::default();
        let r = |tees| PuttRule { tees, ..Default::default() };
        let keys = Tees::ALL.map(|t| rule_key(r(t)));
        let name = |key: &str| rule_name(key, Units::Yards);
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && !keys[0].contains('@'), "{keys:?}");
        assert!(name(&keys[1]).ends_with("middle tees") && name(&keys[0]) == name(keys[2].split('@').next().unwrap()));
        let mut hole = |score, tees, round| b.hole(&Scene { rule: r(tees), ..at(3) }, score, 5, round)[0].kind;
        assert_eq!(hole(5, Tees::Back, 1), Kind::First);
        // Four from the front is a first mark there, not a new best from the back.
        assert_eq!(hole(4, Tees::Front, 2), Kind::First);
        assert_eq!(hole(4, Tees::Back, 3), Kind::Beat);
    }

    #[test]
    fn a_rule_with_its_own_distances_has_its_own_name() {
        let name = |r| rule_name(&rule_key(r), Units::Metres);
        let base = PuttRule::default();
        for p in Putting::CHOICES {
            assert_eq!(name(PuttRule { putting: p, ..base }), p.label());
        }
        assert_eq!(rule_key(PuttRule { putting: Putting::Gimme(3.0), ..base }), "gimme3", "as it was saved before");
        assert_eq!(name(PuttRule { putting: Putting::Gimme(2.5), fringe: true, ..base }), "Gimmes inside 2.5 m, from the fringe");
        assert_eq!(name(PuttRule { two: Some(9.0), chip: true, ..base }), "Auto-putt inside 2.5 m and 9.0 m and a chip");
    }
}
