// SPDX-License-Identifier: Apache-2.0
//! Which shots deserve special effects, and how crazy they may be.
//! Only looks at what has happened: nothing here reaches a ball or a card.

use crate::{Club, Rng, Surface, round::Outcome, swing::Contact};

/// How good a shot was. The higher, the rarer and the crazier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    Good,
    Pure,
    Superb,
    Unbelievable,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Good, Step::Pure, Step::Superb, Step::Unbelievable];

    fn of(n: u8) -> Option<Self> {
        Some(match n {
            0 => return None,
            1 => Step::Good,
            2 => Step::Pure,
            3 => Step::Superb,
            _ => Step::Unbelievable,
        })
    }
    /// From 1 to 4.
    pub fn level(self) -> u8 {
        self as u8 + 1
    }
}

/// What made it good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feat {
    /// Only the strike.
    Struck,
    /// Long for this club, and on the fairway.
    Long,
    /// Close to the flag.
    Near,
    /// A long putt that left nothing to do.
    Lagged,
    /// A putt that dropped.
    Putt,
    /// Holed from off the green.
    HoledOut,
}

/// A hole that took fewer strokes than par.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bird {
    Birdie,
    Eagle,
    Albatross,
    HoleInOne,
}

impl Bird {
    pub fn of(strokes: u32, to_par: i32) -> Option<Self> {
        match (strokes, to_par) {
            (1, _) => Some(Bird::HoleInOne),
            (_, ..=-3) => Some(Bird::Albatross),
            (_, -2) => Some(Bird::Eagle),
            (_, -1) => Some(Bird::Birdie),
            _ => None,
        }
    }
    /// The least that such a hole is worth.
    fn least(self) -> u8 {
        [2, 3, 4, 4][self as usize]
    }
}

/// A shot as it ended, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub club: Club,
    pub contact: Contact,
    pub from: Surface,
    pub end: Surface,
    pub outcome: Outcome,
    /// To the flag, before and after.
    pub before: f64,
    pub left: f64,
    pub total: f64,
    /// As far as this player hits this club with all their might, in the air and on the ground.
    pub usual: f64,
    /// The hole is over, with so many strokes and so many over par.
    pub over: Option<(u32, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub step: Step,
    pub feat: Feat,
    pub bird: Option<Bird>,
}

/// What the strike alone is worth.
pub fn strike(club: Club, contact: Contact) -> Option<Step> {
    match contact {
        _ if club == Club::Putter => None,
        Contact::Perfect => Some(Step::Pure),
        Contact::Great => Some(Step::Good),
        _ => None,
    }
}

/// Shorter putts are expected to drop.
pub const TAP: f64 = 1.5;
/// Nearer than this to the flag it is a chip.
const CHIP: f64 = 40.0;

/// How often `x` is at least as much as one of the marks.
fn past(x: f64, marks: [f64; 4]) -> u8 {
    marks.iter().filter(|m| x >= **m).count() as u8
}

fn result(s: &Shot) -> (u8, Feat) {
    let putter = s.club == Club::Putter && matches!(s.from, Surface::Green | Surface::Fringe);
    if s.outcome == Outcome::Holed {
        return match putter {
            true => (past(s.before, [TAP, 5.0, 9.0, 16.0]), Feat::Putt),
            // From the sand or from far away nobody believes it.
            false => (if s.before > CHIP || s.from == Surface::Sand { 4 } else { 3 }, Feat::HoledOut),
        };
    }
    if s.club == Club::Putter {
        return ((s.before > 7.0 && s.left < 0.02 * s.before + 0.3) as u8, Feat::Lagged);
    }
    let short_grass = matches!(s.end, Surface::Green | Surface::Fringe | Surface::Fairway | Surface::FirstCut);
    // By the share of the way, so a wood from far away is not asked for what a wedge can do.
    let d = s.before.min(230.0);
    let within = |a: f64, b: f64| s.left <= a + b * d;
    let near = match short_grass {
        false => 0,
        _ if s.before < 4.0 => 0,
        _ if s.before < CHIP => within(0.7, 0.055) as u8 + within(0.25, 0.015) as u8,
        _ => within(3.0, 0.06) as u8 + within(1.0, 0.018) as u8 + within(0.35, 0.006) as u8,
    };
    if near > 0 {
        // Out of trouble it is worth one more.
        let trouble = matches!(s.from, Surface::Sand | Surface::DeepRough | Surface::Rock | Surface::Beach | Surface::Waste);
        return (near + trouble as u8, Feat::Near);
    }
    let long = s.club <= Club::Iron5 && s.usual > 1.0 && matches!(s.end, Surface::Fairway | Surface::Green);
    let far = s.total / s.usual;
    (if long { (far >= 0.95) as u8 + (far >= 1.06) as u8 } else { 0 }, Feat::Long)
}

fn lost(s: &Shot) -> bool {
    matches!(s.outcome, Outcome::Water | Outcome::OutOfBounds | Outcome::PickedUp)
}

/// What a shot is worth in all. Most are worth nothing.
pub fn judge(s: &Shot) -> Option<Verdict> {
    let holed = s.outcome == Outcome::Holed;
    if lost(s) {
        return None;
    }
    let bird = s.over.filter(|_| matches!(s.outcome, Outcome::Holed | Outcome::Conceded(_))).and_then(|(n, p)| Bird::of(n, p));
    let struck = strike(s.club, s.contact).map_or(0, Step::level);
    let (mut made, feat) = result(s);
    // Lucky, but not good. A ball in the hole is always good.
    if s.club != Club::Putter && s.contact < Contact::Good && !holed {
        made = 0;
    }
    let feat = if made == 0 || made < struck && feat == Feat::Long { Feat::Struck } else { feat };
    // Well hit and well placed.
    let both = (struck >= 2 && made >= 2) as u8;
    let all = (struck.max(made) + both).max(bird.map_or(0, Bird::least));
    Some(Verdict { step: Step::of(all)?, feat, bird })
}

/// A shot that ends a row of good ones.
pub fn poor(s: &Shot) -> bool {
    let missed = match s.club {
        Club::Putter => s.outcome != Outcome::Holed && (s.before < TAP || s.left > 0.5 + s.before * 0.12),
        _ => s.contact < Contact::Good || matches!(s.end, Surface::Sand | Surface::Water),
    };
    lost(s) || missed && judge(s).is_none()
}

/// Good shots one after another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row(pub u32);

impl Row {
    /// From here on they are on fire.
    pub const FIRE: u32 = 3;

    /// True when this shot has lit the fire.
    pub fn add(&mut self, s: &Shot) -> bool {
        if judge(s).is_some() {
            self.0 += 1;
            return self.0 == Self::FIRE;
        }
        if poor(s) {
            self.0 = 0;
        }
        false
    }
    /// 0 is cold. It burns higher with each good shot, up to 1.
    pub fn heat(self) -> f32 {
        if self.0 < Self::FIRE { 0.0 } else { ((self.0 - Self::FIRE) as f32 * 0.2 + 0.4).min(1.0) }
    }
}

/// One of `n`, but never `last` again.
pub fn another(n: usize, last: Option<usize>, rng: &mut Rng) -> usize {
    match last.filter(|l| *l < n && n > 1) {
        Some(l) => (l + 1 + rng.below(n - 1)) % n,
        None => rng.below(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Contact::*;

    fn shot(club: Club, contact: Contact, before: f64, left: f64) -> Shot {
        let outcome = if left == 0.0 { Outcome::Holed } else { Outcome::InPlay };
        let from = match club {
            Club::Putter => Surface::Green,
            Club::Driver => Surface::Tee,
            _ => Surface::Fairway,
        };
        let end = if left < 15.0 { Surface::Green } else { Surface::Fairway };
        Shot { club, contact, from, end, outcome, before, left, total: before - left, usual: 220.0, over: None }
    }
    fn level(s: &Shot) -> u8 {
        judge(s).map_or(0, |v| v.step.level())
    }

    #[test]
    fn strike_and_result_both_count() {
        let far = |contact, total| Shot { total, ..shot(Club::Driver, contact, 380.0, 170.0) };
        // Strike, metres, step.
        for (contact, total, want) in
            [(Good, 200.0, 0), (Good, 215.0, 1), (Great, 200.0, 1), (Great, 236.0, 2), (Perfect, 200.0, 2), (Perfect, 236.0, 3)]
        {
            assert_eq!(level(&far(contact, total)), want, "{contact:?} {total}");
        }
        // In the rough the length is worth nothing.
        assert_eq!(level(&Shot { end: Surface::Rough, ..far(Good, 240.0) }), 0);
        for (contact, left, want) in [
            (Good, 14.0, 0),
            (Good, 10.0, 1),
            (Good, 3.5, 2),
            (Good, 1.0, 3),
            (Perfect, 3.5, 3),
            (Perfect, 1.0, 4),
            (Good, 0.0, 4),
        ] {
            assert_eq!(level(&shot(Club::Iron7, contact, 140.0, left)), want, "{contact:?} {left}");
        }
    }

    #[test]
    fn a_weak_player_is_measured_by_their_own_clubs() {
        let weak = Shot { total: 130.0, usual: 132.0, ..shot(Club::Driver, Good, 380.0, 250.0) };
        assert_eq!(level(&weak), 1);
        // Three times as far away it may lie further from the flag.
        assert_eq!(level(&shot(Club::Wood5, Good, 180.0, 12.0)), 1);
        assert_eq!(level(&shot(Club::Pitching, Good, 60.0, 12.0)), 0);
    }

    #[test]
    fn poor_shots_get_nothing() {
        for contact in [Poor, Fair] {
            for left in [60.0, 8.0, 0.4] {
                assert_eq!(judge(&shot(Club::Iron7, contact, 140.0, left)), None, "{contact:?} {left}");
            }
        }
        for outcome in [Outcome::Water, Outcome::OutOfBounds, Outcome::PickedUp] {
            let s = Shot { outcome, ..shot(Club::Iron7, Good, 140.0, 2.0) };
            assert_eq!(judge(&s), None);
            assert_eq!(judge(&Shot { contact: Perfect, ..s }), None);
            assert!(poor(&s) && poor(&Shot { contact: Perfect, ..s }));
        }
        // Unless it goes in.
        assert_eq!(level(&shot(Club::Iron7, Poor, 140.0, 0.0)), 4);
        // Nobody celebrates what had to drop, nor what did not.
        assert_eq!(judge(&shot(Club::Putter, Good, 1.0, 0.0)), None);
        assert_eq!(judge(&shot(Club::Putter, Good, 6.0, 0.6)), None);
    }

    #[test]
    fn longer_putts_are_crazier() {
        for (from, want) in [(1.2, 0), (3.0, 1), (6.0, 2), (10.0, 3), (17.0, 4)] {
            assert_eq!(level(&shot(Club::Putter, Good, from, 0.0)), want, "{from}");
        }
        assert_eq!(judge(&shot(Club::Putter, Good, 15.0, 0.3)).unwrap().feat, Feat::Lagged);
    }

    #[test]
    fn holed_from_off_the_green() {
        let chip = shot(Club::Sand, Good, 12.0, 0.0);
        assert_eq!((level(&chip), judge(&chip).unwrap().feat), (3, Feat::HoledOut));
        assert_eq!(level(&Shot { from: Surface::Sand, ..chip }), 4);
        // A way out of the sand counts for more than the same from the grass.
        let out = shot(Club::Sand, Good, 20.0, 1.2);
        assert_eq!((level(&out), level(&Shot { from: Surface::Sand, ..out })), (1, 2));
    }

    #[test]
    fn each_score_is_worth_more_than_the_last() {
        let tap = |strokes, to_par| Shot { over: Some((strokes, to_par)), ..shot(Club::Putter, Good, 0.5, 0.0) };
        let v = |strokes, to_par| judge(&tap(strokes, to_par)).map(|v| (v.step.level(), v.bird.unwrap()));
        assert_eq!(v(4, 0), None);
        assert_eq!(v(3, -1), Some((2, Bird::Birdie)));
        assert_eq!(v(3, -2), Some((3, Bird::Eagle)));
        assert_eq!(v(2, -3), Some((4, Bird::Albatross)));
        assert_eq!(v(1, -2), Some((4, Bird::HoleInOne)));
        // Putts that are given count as they are written down.
        let given = Shot { outcome: Outcome::Conceded(1), over: Some((3, -1)), ..shot(Club::Iron7, Good, 140.0, 14.0) };
        assert_eq!(judge(&given).unwrap().bird, Some(Bird::Birdie));
    }

    #[test]
    fn a_row_burns_until_the_first_poor_one() {
        let (good, tap, bad) =
            (shot(Club::Iron7, Great, 140.0, 20.0), shot(Club::Putter, Good, 0.4, 0.0), shot(Club::Iron7, Poor, 140.0, 20.0));
        let mut r = Row::default();
        assert_eq!([good, good, tap].map(|s| r.add(&s)), [false; 3]);
        assert_eq!((r.heat(), r.add(&good)), (0.0, true));
        let warm = r.heat();
        assert!(!r.add(&good) && r.heat() > warm);
        r.add(&bad);
        assert_eq!((r, r.heat()), (Row(0), 0.0));
    }

    #[test]
    fn never_the_same_twice_running() {
        let mut rng = Rng::new(3);
        let (mut last, mut seen) = (None, [0; 4]);
        for _ in 0..400 {
            let n = another(4, last, &mut rng);
            assert_ne!(Some(n), last);
            seen[n] += 1;
            last = Some(n);
        }
        assert!(seen.iter().all(|n| *n > 60), "{seen:?}");
        assert_eq!(another(1, Some(0), &mut rng), 0);
    }
}
