// SPDX-License-Identifier: Apache-2.0
//! One short tip after a full shot with a real club that did not go well: what happened, and one thing to try.
//!
//! Only what was measured counts, never a guess, and only what the player did: the shot is judged by how the ball left,
//! beside the line it was aimed along, so wind, slope and lie have no part in it. Where the numbers do not show the
//! cause, only what happened is said.

use crate::{Club, Measured, Value};
use alloc::{format, string::String, vec::Vec};

/// What went wrong, for a right-hander or as seen by a left-hander in a mirror.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Curved away, to the right.
    Slice,
    /// Curved round, to the left.
    Hook,
    /// Left to the right of the line.
    Push,
    /// Left to the left of it.
    Pull,
    /// The ball got too little of the club's speed.
    Weak,
    /// Hardly left the ground.
    Low,
    /// Up instead of forward.
    High,
}

/// Why, as far as the numbers show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Unclear,
    /// The face pointed elsewhere than the club moved, by so many degrees.
    Face(u32),
    /// The club came across the ball, by so many degrees.
    Path(u32),
    /// The face pointed beside the target, by so many degrees.
    Aim(u32),
    /// Not in the middle of the face.
    Middle,
    /// Little time for the backswing beside the downswing.
    Rushed,
    /// Already on its way up at a ball on the ground.
    Up,
    /// Steeply down on the ball.
    Down,
}

/// A real shot, as far as it says something about the swing.
#[derive(Clone, Copy, Debug)]
pub struct Swing<'a> {
    pub all: &'a Measured,
    /// None when it is only a guess.
    pub club: Option<Club>,
    pub left_handed: bool,
    pub teed: bool,
    /// The ball ended where it should, whatever the numbers say.
    pub well: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub fault: Fault,
    pub cause: Cause,
    /// What happened.
    pub what: String,
    /// Why, and one thing to try. None where the cause is not clear.
    pub why: Option<String>,
    pub cure: Option<&'static str>,
}

/// What a fault costs, in hundredths of the carry, sideways or in length. Less than this is a good shot.
const FAIR: f64 = 7.0;
/// Curve for each degree of a tilted spin axis. A tour driver with the face 5 degrees open bends by 16 in a hundred and
/// a 6 iron by 11, which is a tilt of about 21 and 12 degrees.
const BEND: f64 = 0.8;
/// Loft from which on the ball climbs the face so much that its speed says little about the strike.
const WEDGE: f64 = 52.0;

/// A full swing, from the ball speed and what is usual for this player. Nothing is said about half shots, chips and putts.
pub fn full(speed: f64, share: f64, pace: f64) -> bool {
    speed > 20.0 && share > 0.65 * pace
}

/// The faults of a shot with what they cost, the dearest first. Empty when it was a good one.
fn faults(s: &Swing) -> Vec<(Fault, Cause, f64)> {
    let mirror = if s.left_handed { -1.0 } else { 1.0 };
    let sure = |v: Value| s.all.sure(v);
    let side = |v: Value| sure(v).map(|x| x * mirror);
    let mut all = Vec::new();
    if s.well {
        return all;
    }
    let start = side(Value::Direction).map_or(0.0, |d| libm::sin(d.to_radians()) * 100.0);
    let bend = side(Value::Axis).unwrap_or(0.0) * BEND;
    let (face, path) = (side(Value::Face), side(Value::Path));
    let wide = start + bend;
    if wide.abs() > FAIR {
        // Only what took it further away. A ball that starts right and comes back is a good one.
        if bend * wide > 0.0 {
            let away = bend > 0.0;
            let cause = match (face, path) {
                (Some(f), Some(p)) if (f - p) * bend > 0.0 && (f - p).abs() >= 2.0 => {
                    // The face points at the target or so and the club comes across.
                    let across = p * bend < 0.0 && p.abs() >= 5.0 && f.abs() < p.abs() * 0.35;
                    if across { Cause::Path(p.abs() as u32) } else { Cause::Face(libm::round((f - p).abs()) as u32) }
                }
                // Heel and toe bend a ball as well.
                _ => Cause::Unclear,
            };
            all.push((if away { Fault::Slice } else { Fault::Hook }, cause, bend.abs()));
        }
        if start * wide > 0.0 {
            let right = start > 0.0;
            let cause = match face {
                Some(f) if f * start > 0.0 && f.abs() >= start.abs() * 0.4 => Cause::Aim(libm::round(f.abs()) as u32),
                _ => Cause::Unclear,
            };
            all.push((if right { Fault::Push } else { Fault::Pull }, cause, start.abs()));
        }
    }
    // The rest is judged by the club, so it has to be certain.
    if let Some(club) = s.club {
        let attack = sure(Value::Attack);
        // Amateurs lose three hundredths beside the tour with a good strike.
        let lost =
            sure(Value::Smash).filter(|_| club.spec().loft < WEDGE).map_or(0.0, |x| (1.0 - x / (club.smash() - 0.03)) * 120.0);
        if lost > FAIR {
            let rushed = sure(Value::Tempo).is_some_and(|t| t < 2.2);
            all.push((Fault::Weak, if rushed { Cause::Rushed } else { Cause::Middle }, lost));
        }
        if let Some(launch) = sure(Value::Launch) {
            let usual = club.spec().angle;
            let least = usual * 0.45;
            if launch < least {
                let cause = match attack {
                    Some(a) if s.teed && club == Club::Driver && a < -3.0 => Cause::Down,
                    Some(a) if !s.teed && a > 0.5 => Cause::Up,
                    _ => Cause::Unclear,
                };
                // Worse than any strike beside the middle that brought it about.
                all.push((Fault::Low, cause, lost.max(0.0) + 12.0 + (least - launch) * 2.0));
            }
            let most = usual + if club == Club::Driver { 9.0 } else { 13.0 };
            if launch > most {
                let cause = match attack {
                    Some(a) if club == Club::Driver && a < -4.0 => Cause::Down,
                    Some(a) if !s.teed && a > 0.5 => Cause::Up,
                    _ => Cause::Unclear,
                };
                all.push((Fault::High, cause, lost.max(0.0) + 8.0 + (launch - most) * 1.5));
            }
        }
    }
    all.sort_by(|a, b| b.2.total_cmp(&a.2));
    all
}

/// Shots looked back on.
const MEMORY: usize = 5;

/// Remembers what was said, so that one fault gets one cure until it is gone.
#[derive(Clone, Debug, Default)]
pub struct Coach {
    /// The last full shots, the newest last. None for a good one.
    seen: Vec<Option<Fault>>,
    /// The cure that was named for a fault.
    cures: Vec<(Fault, Cause, usize)>,
    said: usize,
}

impl Coach {
    /// After every full shot, also a good one. None: nothing to say.
    pub fn look(&mut self, s: &Swing) -> Option<Tip> {
        let all = faults(s);
        let known = |f: Fault| self.seen.iter().filter(|x| **x == Some(f)).count();
        // Whoever works on one thing stays with it, as long as it is nearly as bad as the worst.
        let worst = all.first().map(|x| x.2);
        let pick = all.iter().find(|x| known(x.0) >= 2 && Some(x.2) >= worst.map(|w| w * 0.6)).or(all.first()).copied();
        let times = pick.map_or(0, |p| known(p.0) + 1);
        self.seen.push(pick.map(|x| x.0));
        if self.seen.len() > MEMORY {
            self.seen.remove(0);
        }
        self.cures.retain(|c| self.seen.contains(&Some(c.0)));
        let (fault, cause, _) = pick?;
        self.said += 1;
        // Many words for what happened, and the same cure for as long as the fault stays.
        let words = cures(fault, cause);
        let at = match self.cures.iter().find(|c| c.0 == fault && kin(c.1, cause)) {
            Some(c) => c.2,
            None => {
                self.cures.retain(|c| c.0 != fault);
                self.cures.push((fault, cause, self.said));
                self.said
            }
        };
        let cure = (!words.is_empty()).then(|| words[at % words.len()]);
        let start = s.all.sure(Value::Direction).unwrap_or(0.0) * if s.left_handed { -1.0 } else { 1.0 };
        let what = happened(fault, start, s.left_handed, times, self.said);
        Some(Tip { fault, cause, what, why: why(fault, cause, s.left_handed), cure })
    }

    /// The last shot was taken back: as it was before, only the words go on changing.
    pub fn undo(&mut self, before: Coach) {
        *self = Self { said: self.said, ..before };
    }
}

/// The same cause with another number of degrees.
fn kin(a: Cause, b: Cause) -> bool {
    core::mem::discriminant(&a) == core::mem::discriminant(&b)
}

/// Right or left as the player sees it.
fn way(right: bool, left_handed: bool) -> &'static str {
    if right != left_handed { "right" } else { "left" }
}

/// `start` is the direction the ball left in, degrees, for a right-hander.
fn happened(fault: Fault, start: f64, left_handed: bool, times: usize, n: usize) -> String {
    let to = |right| way(right, left_handed);
    let pick = |words: &[String]| words[n % words.len()].clone();
    if times >= 3 {
        let again = match fault {
            Fault::Slice => format!("Curved {} again", to(true)),
            Fault::Hook => format!("Curved {} again", to(false)),
            Fault::Push => format!("Started {} again", to(true)),
            Fault::Pull => format!("Started {} again", to(false)),
            Fault::Weak => "Not quite the middle again".into(),
            Fault::Low => "Low again".into(),
            Fault::High => "Very high again".into(),
        };
        return pick(&[
            format!("{again}. One thing at a time."),
            format!("{again}. Stay with it."),
            format!("{again}. Keep at it."),
        ]);
    }
    match fault {
        Fault::Slice | Fault::Hook => {
            let right = fault == Fault::Slice;
            let (w, other) = (to(right), to(!right));
            // Along the way it curved, or against it.
            let along = if right { start } else { -start };
            if along > 1.7 {
                pick(&[
                    format!("It started {w} and curved further {w}."),
                    format!("Off to the {w}, and then still more {w}."),
                    format!("Started {w}, curved {w}."),
                ])
            } else if along < -1.7 {
                pick(&[
                    format!("It started {other} and came back too far {w}."),
                    format!("Off to the {other}, then a big curve to the {w}."),
                    format!("Started {other}, ended {w}."),
                ])
            } else {
                pick(&[
                    format!("It curved to the {w}."),
                    format!("A curve to the {w}."),
                    format!("Good start, then it bent {w}."),
                ])
            }
        }
        Fault::Push | Fault::Pull => {
            let w = to(fault == Fault::Push);
            pick(&[
                format!("It started {w} of your line."),
                format!("It set off to the {w}."),
                format!("The ball left {w} of where you aimed."),
            ])
        }
        Fault::Weak => pick(&[
            "The ball came off a little weak.".into(),
            "Not all of your speed reached the ball.".into(),
            "There was more in that swing.".into(),
        ]),
        Fault::Low => pick(&["That one stayed low.".into(), "It hardly got up.".into(), "A low one along the ground.".into()]),
        Fault::High => pick(&[
            "It went up more than forward.".into(),
            "Very high, so it lost length.".into(),
            "That one climbed too much.".into(),
        ]),
    }
}

fn why(fault: Fault, cause: Cause, left_handed: bool) -> Option<String> {
    let open = matches!(fault, Fault::Slice | Fault::Push);
    let to = |right| way(right, left_handed);
    let grade = |d: u32| if d == 1 { "1 degree".into() } else { format!("{d} degrees") };
    Some(match cause {
        Cause::Unclear => return None,
        Cause::Face(d) => format!("The clubface was {} {} to your swing.", grade(d), if open { "open" } else { "closed" }),
        Cause::Path(d) => format!("Your club moved {} to the {} through the ball.", grade(d), to(!open)),
        Cause::Aim(d) => format!("The clubface pointed {} to the {}.", grade(d), to(open)),
        Cause::Middle => "It probably missed the middle of the clubface.".into(),
        Cause::Rushed => "The backswing was short and quick beside the way down.".into(),
        Cause::Up => "The club was already on its way up.".into(),
        Cause::Down => "The club came down steeply on the ball.".into(),
    })
}

/// One thing to try, in several wordings. Where each comes from: the notes of the makers.
fn cures(fault: Fault, cause: Cause) -> &'static [&'static str] {
    match (fault, cause) {
        (_, Cause::Unclear) => &[],
        (Fault::Slice, Cause::Face(_)) => &[
            "Feel the clubface close a little earlier.",
            "Turn your upper hand a little further over the grip.",
            "Let your forearms roll over as you swing through.",
        ],
        (Fault::Slice, _) => &[
            "Feel the club come to the ball from closer to your body.",
            "Swing out towards the ball, not across it.",
            "Start down with your hips and let the arms follow.",
        ],
        (Fault::Hook, Cause::Face(_)) => &[
            "Turn your upper hand a little back on the grip.",
            "Keep turning your body so the hands need not hurry.",
            "Feel the clubface stay square a little longer.",
        ],
        (Fault::Hook, _) => &[
            "After the ball, let the club swing round your body.",
            "Turn your chest to the target as you swing through.",
            "Take the club straight back, not round behind you.",
        ],
        (Fault::Push, _) => &[
            "Turn your chest all the way to the target.",
            "Play the ball a little further forward.",
            "Check at the start that the clubface looks at the target.",
        ],
        (Fault::Pull, _) => &[
            "Play the ball a little further back.",
            "Check that feet and shoulders point along your line.",
            "Check at the start that the clubface looks at the target.",
        ],
        (_, Cause::Rushed) => &[
            "Finish the backswing before you start down.",
            "Feel a short pause at the top.",
            "Count one, two, three going back, and one coming down.",
        ],
        (Fault::Weak, _) => &[
            "Swing a little easier and look for the middle of the face.",
            "Keep your balance to the end of the swing.",
            "Hold the club a little lighter and swing smoothly.",
        ],
        (Fault::Low, Cause::Down) => &[
            "Tee it higher: half the ball above the club.",
            "Play the ball opposite your front heel.",
            "Feel the club brush upwards through the ball.",
        ],
        (Fault::High, Cause::Down) => &[
            "Play the ball opposite your front heel.",
            "Feel a wide, shallow swing along the ground.",
            "Sweep the ball off the tee.",
        ],
        (Fault::High, _) => &[
            "Play the ball a little further back.",
            "Keep your hands ahead of the club at the ball.",
            "Trust the loft: the club lifts the ball for you.",
        ],
        (Fault::Low, _) => &[
            "Put your weight on the front foot as you swing through.",
            "Brush the grass just after the ball.",
            "Stay down: keep your chest over the ball.",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::*;

    fn shot(values: &[(Value, f64)]) -> Measured {
        let mut m = Measured::default();
        values.iter().for_each(|(v, x)| m.set(*v, *x));
        m
    }
    /// The same swing in a mirror.
    fn mirrored(m: &Measured) -> Measured {
        let mut n = *m;
        for v in [Direction, Axis, Face, Path] {
            n.set(v, m.sure(v).map(|x| -x));
        }
        n
    }
    fn look(m: &Measured, club: Option<Club>, teed: bool, left_handed: bool) -> Option<Tip> {
        Coach::default().look(&Swing { all: m, club, left_handed, teed, well: false })
    }
    fn iron(m: &Measured) -> Option<Tip> {
        look(m, Some(Club::Iron7), false, false)
    }

    /// Each fault from numbers a monitor would send, for both hands.
    #[test]
    fn every_fault_is_found() {
        let slice = [(Direction, 3.0), (Axis, 18.0), (Face, 4.0), (Path, -1.0)];
        let across = [(Direction, -2.0), (Axis, 20.0), (Face, -1.0), (Path, -7.0)];
        let hook = [(Direction, -2.0), (Axis, -16.0), (Face, -3.0), (Path, 2.0)];
        let round = [(Direction, 1.0), (Axis, -18.0), (Face, 1.0), (Path, 7.0)];
        let push = [(Direction, 6.0), (Axis, 1.0), (Face, 6.0), (Path, 5.0)];
        let pull = [(Direction, -6.0), (Axis, 0.0), (Face, -6.0), (Path, -6.0)];
        let weak = [(BallSpeed, 38.0), (ClubSpeed, 34.0), (Launch, 18.0), (Attack, -3.0)];
        let rushed = [(BallSpeed, 38.0), (ClubSpeed, 34.0), (Launch, 18.0), (Backswing, 0.6), (Downswing, 0.3)];
        let low = [(BallSpeed, 38.0), (ClubSpeed, 34.0), (Launch, 4.0), (Attack, 2.0)];
        let high = [(BallSpeed, 40.0), (ClubSpeed, 33.0), (Launch, 34.0), (Attack, 1.5)];
        for (values, fault, cause) in [
            (&slice[..], Fault::Slice, Cause::Face(5)),
            (&across, Fault::Slice, Cause::Path(7)),
            (&hook, Fault::Hook, Cause::Face(5)),
            (&round, Fault::Hook, Cause::Path(7)),
            (&push, Fault::Push, Cause::Aim(6)),
            (&pull, Fault::Pull, Cause::Aim(6)),
            (&weak, Fault::Weak, Cause::Middle),
            (&rushed, Fault::Weak, Cause::Rushed),
            (&low, Fault::Low, Cause::Up),
            (&high, Fault::High, Cause::Up),
        ] {
            let m = shot(values);
            let t = iron(&m).unwrap();
            assert_eq!((t.fault, t.cause), (fault, cause), "{t:?}");
            assert!(t.why.is_some() && t.cure.is_some(), "{t:?}");
            let left = look(&mirrored(&m), Some(Club::Iron7), false, true).unwrap();
            assert_eq!((left.fault, left.cause, left.cure), (fault, cause, t.cure));
            let swap = |s: &str| s.replace("right", "#").replace("left", "right").replace('#', "left");
            assert_eq!(left.what, if matches!(fault, Fault::Weak | Fault::Low | Fault::High) { t.what } else { swap(&t.what) });
        }
        let down = shot(&[(BallSpeed, 60.0), (ClubSpeed, 43.0), (Launch, 3.0), (Attack, -6.0)]);
        let t = look(&down, Some(Club::Driver), true, false).unwrap();
        assert_eq!((t.fault, t.cause), (Fault::Low, Cause::Down));
    }

    #[test]
    fn the_words_say_what_the_numbers_say() {
        let t = iron(&shot(&[(Direction, 4.0), (Axis, 18.0), (Face, 5.0), (Path, 0.0)])).unwrap();
        assert!(t.what.matches("right").count() == 2 || t.what.contains("further"), "{t:?}");
        assert_eq!(t.why.as_deref(), Some("The clubface was 5 degrees open to your swing."));
        let t = iron(&shot(&[(Direction, -2.0), (Axis, 20.0), (Face, -1.0), (Path, -7.0)])).unwrap();
        assert_eq!(t.why.as_deref(), Some("Your club moved 7 degrees to the left through the ball."));
        // Never "a good start" of a ball that set off to the other side.
        let m = shot(&[(Direction, -5.0), (Axis, 30.0)]);
        let mut c = Coach::default();
        for left_handed in [false, true, false] {
            let m = if left_handed { mirrored(&m) } else { m };
            let t = c.look(&Swing { all: &m, club: None, left_handed, teed: true, well: false }).unwrap();
            assert!(t.what.contains("left") && t.what.contains("right") || t.what.contains("again"), "{t:?}");
        }
    }

    #[test]
    fn good_shots_are_left_alone() {
        // Straight; a draw that comes back to the line; a little weak; one that ended well.
        for m in [
            shot(&[(Direction, 1.0), (Axis, 2.0), (BallSpeed, 54.0), (ClubSpeed, 40.0), (Launch, 17.0)]),
            shot(&[(Direction, 4.0), (Axis, -9.0), (Face, 3.0), (Path, 6.0)]),
            shot(&[(BallSpeed, 50.0), (ClubSpeed, 39.0), (Launch, 20.0)]),
            Measured::default(),
        ] {
            assert_eq!(iron(&m), None, "{m:?}");
        }
        // A lob wedge gives the ball little speed, however well it is hit.
        let m = shot(&[(BallSpeed, 27.0), (ClubSpeed, 27.5), (Launch, 33.0)]);
        assert_eq!(look(&m, Some(Club::Lob), false, false), None);
        let m = shot(&[(Direction, 9.0), (Face, 9.0)]);
        assert_eq!(Coach::default().look(&Swing { all: &m, club: None, left_handed: false, teed: true, well: true }), None);
        assert!(full(40.0, 0.8, 0.85) && !full(15.0, 0.8, 0.85) && !full(25.0, 0.4, 0.85));
    }

    #[test]
    fn a_guess_or_a_missing_number_blames_nobody() {
        // No club data: what happened and no more.
        let t = iron(&shot(&[(Direction, 5.0), (Axis, 20.0)])).unwrap();
        assert_eq!((t.fault, t.cause, t.why, t.cure), (Fault::Slice, Cause::Unclear, None, None));
        // The ball bent against face and path: heel or toe.
        let t = iron(&shot(&[(Axis, 20.0), (Face, -2.0), (Path, 1.0)])).unwrap();
        assert_eq!(t.cause, Cause::Unclear);
        // Guesses do not count at all.
        let mut m = Measured::default();
        for (v, x) in [(Axis, 30.0), (Direction, 12.0), (Launch, 2.0), (ClubSpeed, 60.0)] {
            m.guess(v, x);
        }
        m.set(BallSpeed, 40.0);
        assert_eq!(iron(&m), None);
        // A club nobody is sure of: nothing about height and strike.
        let m = shot(&[(BallSpeed, 38.0), (ClubSpeed, 34.0), (Launch, 4.0)]);
        assert!(iron(&m).is_some() && look(&m, None, false, false).is_none());
    }

    #[test]
    fn one_fault_keeps_one_cure_until_it_is_gone() {
        let slice = shot(&[(Direction, 3.0), (Axis, 16.0), (Face, 4.0), (Path, -1.0)]);
        let more = shot(&[(Direction, 3.0), (Axis, 19.0), (Face, 5.0), (Path, -1.0)]);
        // A push that is a little worse than its slice.
        let push = shot(&[(Direction, 9.0), (Axis, 14.0), (Face, 11.0), (Path, 7.0)]);
        let good = shot(&[(Direction, 0.0), (Axis, 0.0)]);
        let mut c = Coach::default();
        let mut say = |m: &Measured| c.look(&Swing { all: m, club: None, left_handed: false, teed: true, well: false });
        let (a, b) = (say(&slice).unwrap(), say(&more).unwrap());
        assert!(a.cure == b.cure && a.what != b.what, "{a:?} {b:?}");
        let third = say(&push).unwrap();
        assert_eq!((third.fault, third.cure), (Fault::Slice, a.cure));
        assert!(third.what.contains("again"), "{third:?}");
        // Five good ones and it is forgotten.
        (0..5).for_each(|_| assert_eq!(say(&good), None));
        assert!(!say(&slice).unwrap().what.contains("again"));
        assert_eq!(say(&push).unwrap().fault, Fault::Push);
    }

    #[test]
    fn a_shot_taken_back_is_forgotten() {
        let slice = shot(&[(Axis, 16.0)]);
        let mut c = Coach::default();
        for _ in 0..6 {
            let t = c.look(&Swing { all: &slice, club: None, left_handed: false, teed: true, well: false }).unwrap();
            assert!(!t.what.contains("again"));
            c.undo(Coach::default());
        }
        // A good one taken back drives nothing out of the memory.
        let (good, look) = (Measured::default(), |c: &mut Coach, m: &Measured| {
            c.look(&Swing { all: m, club: None, left_handed: false, teed: true, well: false })
        });
        let first = look(&mut c, &slice).unwrap();
        (0..4).for_each(|_| assert_eq!(look(&mut c, &good), None));
        let before = c.clone();
        look(&mut c, &good);
        c.undo(before);
        assert_eq!(look(&mut c, &slice).unwrap().cure, first.cure);
        assert_eq!(c.seen.iter().flatten().count(), 1);
    }

    /// Kind and short enough to be read from two or three metres.
    #[test]
    fn every_wording_is_short() {
        let causes = [
            Cause::Unclear,
            Cause::Face(12),
            Cause::Path(12),
            Cause::Aim(12),
            Cause::Middle,
            Cause::Rushed,
            Cause::Up,
            Cause::Down,
        ];
        for f in [Fault::Slice, Fault::Hook, Fault::Push, Fault::Pull, Fault::Weak, Fault::Low, Fault::High] {
            for c in causes {
                assert!(why(f, c, true).is_none_or(|w| w.len() < 60));
                let all = cures(f, c);
                assert!(all.len() >= 3 || c == Cause::Unclear);
                assert!(all.iter().all(|w| w.len() < 60 && w.ends_with('.')), "{all:?}");
            }
            for (n, times) in [(0, 1), (1, 1), (2, 1), (0, 3), (1, 4), (2, 5)] {
                for start in [-9.0, 0.0, 9.0] {
                    assert!(happened(f, start, false, times, n).len() < 52);
                }
            }
        }
    }
}
