// SPDX-License-Identifier: Apache-2.0
use fairwhirl_core::{
    Club, Launch, Measured, Value,
    likely::{Clues, Likely, Numbers, is_putt},
};
use std::fmt;

/// What a monitor reported, in m/s, degrees, rpm and metres. Angles are
/// positive to the right of the target line, for either hand, and upwards.
/// Leave out what was not measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measurements {
    pub ball_speed: Option<f64>,
    pub angle: Option<f64>,
    pub direction: Option<f64>,
    pub spin: Option<f64>,
    /// Spin axis tilt. Positive curves right.
    pub axis: Option<f64>,
    pub backspin: Option<f64>,
    pub sidespin: Option<f64>,
    pub club_speed: Option<f64>,
    pub path: Option<f64>,
    pub face: Option<f64>,
    pub attack: Option<f64>,
    pub carry: Option<f64>,
    /// The monitor worked the spin out from other values.
    pub spin_estimated: bool,
    /// What does not change how the ball flies: the club and the swing. [`Shot::numbers`] adds the rest.
    pub more: Measured,
}

/// One real shot, yielded once.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// The same shot always has the same id, also after a reconnect.
    pub id: u64,
    pub source: &'static str,
    pub device: String,
    /// Slow and along the ground.
    pub putt: bool,
    /// m/s
    pub ball_speed: f64,
    pub measured: Measurements,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Measured,
    Estimated,
}

/// A shot ready to fly, and where each value came from. Ball speed is always
/// measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub launch: Launch,
    pub angle: Origin,
    pub direction: Origin,
    pub spin: Origin,
    pub axis: Origin,
    /// m/s
    pub club_speed: f64,
    pub club: Origin,
}

/// Why a reading was not used. `Display` gives a sentence for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    PracticeSwing,
    NoBallData,
    TooSlow,
    Implausible(&'static str),
    Duplicate,
    NotArmed,
    Misread,
}

impl fmt::Display for Reject {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Reject::PracticeSwing => f.write_str("Practice swing. No ball was hit."),
            Reject::NoBallData => f.write_str("The monitor did not see the ball. Please hit again."),
            Reject::TooSlow => f.write_str("The ball barely moved, so it was not counted."),
            Reject::Implausible(what) => write!(f, "Misread: the {what} makes no sense. Please hit again."),
            Reject::Duplicate => f.write_str("This shot was already counted."),
            Reject::NotArmed => f.write_str("Not waiting for a shot, so it was not counted."),
            Reject::Misread => f.write_str("The monitor could not read the shot. Please hit again."),
        }
    }
}

/// Slowest ball counted, m/s. A short chip is about 3.
const MIN_SPEED: f64 = 1.5;
/// What a putt has when nobody measured it, rpm. Measured ones have next to none: 47 back to 42 forward with ten
/// putters, 26 forward for a professional. Sources in `core/tests/putts.rs`.
const PUTT_SPIN: f64 = 0.0;
/// The same on the green, where a real putt is waited for.
const MIN_PUTT: f64 = 0.2;

/// What the other numbers can be at all. A tour player is at the ball a second after the first move, a slow beginner in two.
const SENSE: [(Value, f64, f64); 16] = [
    (Value::Marked, 0.0, 1.0),
    (Value::Loft, -10.0, 80.0),
    (Value::Lie, -45.0, 45.0),
    (Value::SpinLoft, -10.0, 90.0),
    (Value::ImpactSpeed, 0.1, 75.0),
    (Value::AfterSpeed, 0.1, 75.0),
    (Value::Closure, -10_000.0, 10_000.0),
    (Value::ImpactAcross, -80.0, 80.0),
    (Value::ImpactHigh, -80.0, 80.0),
    (Value::LowPoint, -1.0, 1.0),
    (Value::Plane, 0.0, 90.0),
    (Value::PlaneSide, -60.0, 60.0),
    (Value::Smash, 0.4, 1.75),
    (Value::Backswing, 0.2, 4.0),
    (Value::Downswing, 0.08, 1.5),
    (Value::FollowThrough, 0.02, 4.0),
];

fn within(v: Option<f64>, lo: f64, hi: f64) -> Option<f64> {
    v.filter(|v| v.is_finite() && *v >= lo && *v <= hi)
}

impl Measurements {
    /// Refuse what cannot be a shot. Drop side values that make no sense, so
    /// that one bad number does not cost the player the shot.
    pub(crate) fn check(mut self, putting: bool) -> Result<(f64, Self), Reject> {
        self.club_speed = within(self.club_speed, 0.1, 75.0);
        let speed = match self.ball_speed {
            Some(v) if !v.is_finite() || !(-0.001..=105.0).contains(&v) => return Err(Reject::Implausible("ball speed")),
            Some(v) if v > 0.001 => v,
            _ if self.club_speed.is_some() => return Err(Reject::PracticeSwing),
            _ => return Err(Reject::NoBallData),
        };
        if speed < if putting { MIN_PUTT } else { MIN_SPEED } {
            return Err(Reject::TooSlow);
        }
        if self.angle.is_some() && within(self.angle, -20.0, 80.0).is_none() {
            return Err(Reject::Implausible("launch angle"));
        }
        if self.direction.is_some() && within(self.direction, -60.0, 60.0).is_none() {
            return Err(Reject::Implausible("start direction"));
        }
        // A full shot with next to no spin means the spin was not seen.
        let least = if speed > 18.0 { 300.0 } else { 0.0 };
        self.backspin = within(self.backspin, -5000.0, 14_000.0);
        self.sidespin = within(self.sidespin, -8000.0, 8000.0);
        self.spin = within(self.spin, least, 14_000.0);
        self.axis = within(self.axis, -60.0, 60.0);
        if let (None, Some(back)) = (self.spin, self.backspin) {
            let (total, axis) = Launch::spin_from_parts(back, self.sidespin.unwrap_or(0.0));
            self.spin = within(Some(total), least, 14_000.0);
            if self.sidespin.is_some() && self.spin.is_some() {
                self.axis = self.axis.or(within(Some(axis), -60.0, 60.0));
            }
        }
        // Without spin its axis means nothing.
        self.axis = self.axis.filter(|_| self.spin.is_some_and(|s| s > 0.0));
        // All of them exactly level means that the club was not seen.
        if [self.path, self.face, self.attack].iter().flatten().all(|v| *v == 0.0) {
            (self.path, self.face, self.attack) = (None, None, None);
        }
        self.path = within(self.path, -45.0, 45.0);
        self.face = within(self.face, -60.0, 60.0);
        self.attack = within(self.attack, -30.0, 30.0);
        self.carry = within(self.carry, 0.0, 450.0);
        self.club_speed = self.club_speed.filter(|c| (0.4..=1.75).contains(&(speed / c)));
        let mut more = Measured::default();
        for (v, lo, hi) in SENSE {
            more.set(v, within(self.more.sure(v), lo, hi));
        }
        self.more = more;
        Ok((speed, self))
    }
}

/// Whether a ball rolls off like a putt. A putting mat does not measure the angle, so on
/// the green a slow ball without one is a putt too.
pub(crate) fn rolls(m: &Measurements, speed: f64, putting: bool) -> bool {
    is_putt(speed, m.angle.or(putting.then_some(0.0)))
}

impl Shot {
    /// What the measured numbers say about the rest of them and about the club.
    pub fn likely(&self, clues: &Clues) -> Likely {
        let m = &self.measured;
        let spin = m.spin.filter(|_| !m.spin_estimated);
        Numbers { speed: self.ball_speed, angle: m.angle, spin, club_speed: m.club_speed }.likely(clues)
    }

    /// All that is known before the ball has flown. A value the monitor left out is here only where the flight needs one,
    /// and then it is a guess.
    pub fn numbers(&self) -> Measured {
        let (m, r) = (&self.measured, self.reading());
        let mut all = m.more;
        let mut put = |v: Value, x: f64, o: Origin| if o == Origin::Measured { all.set(v, x) } else { all.guess(v, x) };
        put(Value::BallSpeed, self.ball_speed, Origin::Measured);
        put(Value::Launch, r.launch.angle, r.angle);
        put(Value::Direction, r.launch.direction, r.direction);
        put(Value::Spin, r.launch.spin, r.spin);
        put(Value::Axis, r.launch.axis, r.axis);
        put(Value::ClubSpeed, r.club_speed, r.club);
        for (v, x) in [(Value::Attack, m.attack), (Value::Path, m.path), (Value::Face, m.face), (Value::OwnCarry, m.carry)] {
            all.set(v, x);
        }
        // Parts of a spin that was itself worked out are no better than it.
        if !m.spin_estimated {
            all.set(Value::BackSpin, m.backspin);
            all.set(Value::SideSpin, m.sidespin.filter(|_| m.backspin.is_some()));
        }
        all
    }

    /// The launch, with anything the monitor left out estimated from what it did
    /// measure. No club is asked for: the ball does not know it either.
    pub fn reading(&self) -> Reading {
        let m = &self.measured;
        let origin = |v: Option<f64>| if v.is_some() { Origin::Measured } else { Origin::Estimated };
        let (usual, putter) = (self.likely(&Clues::default()), Club::Putter.spec());
        let angle = m.angle.unwrap_or(if self.putt { putter.angle } else { usual.angle });
        // The ball starts mostly where the face points.
        let direction = m.direction.unwrap_or(match (m.face, m.path) {
            (Some(f), Some(p)) => 0.8 * f + 0.2 * p,
            (Some(f), None) => f,
            _ => 0.0,
        });
        // A spin that was worked out and not seen says nothing about a putt.
        let spin = match m.spin.filter(|_| !(self.putt && m.spin_estimated)) {
            // The total has no sign. A putt can also leave the face rolling forward.
            Some(s) if self.putt && m.backspin.is_some_and(|b| b < 0.0) => -s,
            Some(s) => s,
            None if self.putt => PUTT_SPIN,
            None => usual.spin,
        };
        // The axis tips by the face-to-path angle over the spin loft.
        let axis = m.axis.unwrap_or(match (m.face, m.path) {
            (Some(f), Some(p)) if !self.putt => {
                let loft = (angle / 0.8 - m.attack.unwrap_or(-2.0)).clamp(8.0, 70.0);
                ((f - p).to_radians().tan() / loft.to_radians().tan()).atan().to_degrees().clamp(-45.0, 45.0)
            }
            _ => 0.0,
        });
        Reading {
            launch: Launch { speed: self.ball_speed, angle, direction: direction.clamp(-60.0, 60.0), spin, axis },
            angle: origin(m.angle),
            direction: origin(m.direction),
            spin: if m.spin_estimated { Origin::Estimated } else { origin(m.spin) },
            axis: origin(m.axis),
            club_speed: m.club_speed.unwrap_or(if self.putt { self.ball_speed / Club::Putter.smash() } else { usual.club_speed }),
            club: origin(m.club_speed),
        }
    }
}

/// FNV-1a: small and the same on every platform and version.
pub(crate) struct Hash(pub u64);

impl Hash {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    pub fn bytes(mut self, b: &[u8]) -> Self {
        for x in b {
            self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100_0000_01b3);
        }
        self
    }
    /// Length first, so that neighbouring texts cannot run together.
    pub fn text(self, s: &str) -> Self {
        self.num(s.len() as u64).bytes(s.as_bytes())
    }
    pub fn num(self, n: u64) -> Self {
        self.bytes(&n.to_le_bytes())
    }
    pub fn values(self, m: &Measurements) -> Self {
        [
            m.ball_speed,
            m.angle,
            m.direction,
            m.spin,
            m.axis,
            m.backspin,
            m.sidespin,
            m.club_speed,
            m.path,
            m.face,
            m.attack,
            m.carry,
        ]
        .into_iter()
        .chain(Value::ALL.iter().map(|v| m.more.sure(*v)))
        .fold(self, |h, v| h.num(v.map_or(u64::MAX, f64::to_bits)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::units::MPH;

    fn shot(m: Measurements) -> Shot {
        let (ball_speed, measured) = m.check(false).unwrap();
        Shot { id: 1, source: "t", device: "t".into(), putt: rolls(&measured, ball_speed, false), ball_speed, measured }
    }
    fn ball(speed: f64) -> Measurements {
        Measurements { ball_speed: Some(speed), ..Default::default() }
    }

    /// A putt without a measured spin has that of usual putts, and one that rolls forward keeps its sign.
    #[test]
    fn the_spin_of_a_putt() {
        let spin = |spin, backspin, spin_estimated| {
            let measured =
                Measurements { ball_speed: Some(2.8), angle: Some(2.0), spin, backspin, spin_estimated, ..Default::default() };
            Shot { id: 1, source: "t", device: "t".into(), putt: true, ball_speed: 2.8, measured }.reading().launch.spin
        };
        assert_eq!(spin(None, None, false), PUTT_SPIN);
        assert_eq!(spin(Some(900.0), None, true), PUTT_SPIN);
        assert_eq!(spin(Some(40.0), Some(40.0), false), 40.0);
        assert_eq!(spin(Some(40.0), Some(-40.0), false), -40.0);
        assert_eq!(spin(Some(0.0), None, false), 0.0);
    }

    #[test]
    fn full_measurements_pass_through() {
        let m = Measurements {
            angle: Some(12.5),
            direction: Some(-1.2),
            spin: Some(2800.0),
            axis: Some(4.0),
            club_speed: Some(45.0),
            ..ball(67.0)
        };
        let r = shot(m).reading();
        assert_eq!(r.launch, Launch { speed: 67.0, angle: 12.5, direction: -1.2, spin: 2800.0, axis: 4.0 });
        assert_eq!([r.angle, r.direction, r.spin, r.axis, r.club], [Origin::Measured; 5]);
    }

    #[test]
    fn ball_speed_alone_is_enough() {
        for mph in [4.0, 20.0, 50.0, 70.0, 90.0, 120.0, 150.0, 190.0] {
            let r = shot(ball(mph * MPH)).reading();
            assert!(r.launch.plausible() && (8.0..42.0).contains(&r.launch.angle), "{mph} {r:?}");
            assert!(r.launch.spin > 1500.0 && r.launch.spin < 11_000.0, "{mph} {r:?}");
            assert_eq!([r.angle, r.direction, r.spin, r.axis, r.club], [Origin::Estimated; 5]);
            assert!((1.0..=1.65).contains(&(r.launch.speed / r.club_speed)), "{mph}");
        }
    }

    /// Published launches, see `core/tests/published.rs`: ball speed and club speed in mph,
    /// launch angle, spin. One number at a time is left out and must come back near enough.
    #[test]
    fn what_is_missing_comes_back_near_the_published_tables() {
        let table = [
            ("tour driver", 167.0, 113.0, 10.9, 2686.0),
            ("women's tour driver", 140.0, 94.0, 13.2, 2611.0),
            ("amateur driver", 132.6, 93.4, 12.6, 3275.0),
            ("94 mph driver", 137.0, 94.0, 13.6, 2772.0),
            ("tour 7 iron", 120.0, 90.0, 16.3, 7097.0),
            ("women's tour 7 iron", 104.0, 76.0, 19.0, 6699.0),
            ("80 mph 6 iron", 110.0, 80.0, 16.9, 5956.0),
            ("tour wedge", 102.0, 83.0, 24.2, 9304.0),
            ("women's tour wedge", 86.0, 70.0, 25.6, 8403.0),
            ("72 mph wedge", 86.0, 72.0, 26.7, 8408.0),
        ];
        for (name, speed, club, angle, spin) in table {
            let all = Measurements { angle: Some(angle), spin: Some(spin), club_speed: Some(club * MPH), ..ball(speed * MPH) };
            let r = shot(Measurements { spin: None, ..all }).reading();
            assert!((r.launch.spin / spin - 1.0).abs() < 0.25, "{name}: spin {:.0}, published {spin}", r.launch.spin);
            let r = shot(Measurements { angle: None, ..all }).reading();
            assert!((r.launch.angle - angle).abs() < 3.0, "{name}: launch {:.1}, published {angle}", r.launch.angle);
            let r = shot(Measurements { club_speed: None, ..all }).reading();
            assert!((r.club_speed / MPH / club - 1.0).abs() < 0.08, "{name}: club {:.0} mph", r.club_speed / MPH);
        }
        // A putt rolls: hardly any spin, and the head is slower than the ball.
        let r = shot(Measurements { angle: Some(2.0), ..ball(6.0 * MPH) }).reading();
        assert!(r.launch.spin < 100.0 && (3.0..5.0).contains(&(r.club_speed / MPH)), "{r:?}");
    }

    #[test]
    fn missing_axis_follows_face_and_path() {
        let m = |face, path| Measurements { face: Some(face), path: Some(path), ..ball(60.0) };
        let r = shot(m(2.0, -2.0)).reading();
        assert!(r.launch.axis > 5.0 && r.launch.direction > 0.0 && r.axis == Origin::Estimated, "{r:?}");
        assert!(shot(m(-2.0, 2.0)).reading().launch.axis < -5.0);
    }

    #[test]
    fn parts_make_total_spin() {
        let m = Measurements { backspin: Some(3000.0), sidespin: Some(-600.0), ..ball(60.0) };
        let r = shot(m).reading();
        assert!((r.launch.spin - 3059.4).abs() < 0.1 && r.launch.axis < -11.0);
        assert_eq!((r.spin, r.axis), (Origin::Measured, Origin::Measured));
    }

    #[test]
    fn every_number_says_where_it_is_from() {
        let mut m = Measurements { attack: Some(-3.5), face: Some(1.5), path: Some(-2.0), ..ball(60.0) };
        for (v, x) in [(Value::Backswing, 0.75), (Value::Downswing, 0.25), (Value::Loft, 900.0)] {
            m.more.set(v, x);
        }
        let n = shot(m).numbers();
        for (v, want) in [(Value::Attack, -3.5), (Value::FaceToPath, 3.5), (Value::Tempo, 3.0), (Value::BallSpeed, 60.0)] {
            assert_eq!(n.sure(v), Some(want), "{v:?}");
        }
        // Not sent, or nonsense: missing. Needed for the flight: a guess, and so is what follows from it.
        assert_eq!((n.get(Value::Loft), n.get(Value::Closure), n.get(Value::OwnCarry)), (None, None, None));
        for v in [Value::Launch, Value::Spin, Value::BackSpin, Value::ClubSpeed, Value::Smash] {
            assert!(n.get(v).is_some_and(|x| x.1), "{v:?}");
        }
        let seen = Measurements { spin: Some(2800.0), axis: Some(-5.0), club_speed: Some(44.0), ..m };
        let n = shot(seen).numbers();
        assert!((n.sure(Value::SideSpin).unwrap() + 244.0).abs() < 0.1 && n.sure(Value::Smash).is_some());
        let n = shot(Measurements { spin_estimated: true, backspin: Some(2790.0), ..seen }).numbers();
        assert!(n.sure(Value::Spin).is_none() && n.sure(Value::BackSpin).is_none() && n.get(Value::BackSpin).is_some());
    }

    #[test]
    fn unseen_spin_and_club_are_estimated_not_fatal() {
        let m = Measurements { spin: Some(0.0), axis: Some(3.0), club_speed: Some(10.0), ..ball(60.0) };
        let s = shot(m);
        assert_eq!((s.measured.spin, s.measured.axis, s.measured.club_speed), (None, None, None));
        assert!(s.reading().launch.spin > 2000.0);
        let m = Measurements { spin: Some(2500.0), spin_estimated: true, ..ball(60.0) };
        let r = shot(m).reading();
        assert_eq!((r.launch.spin, r.spin), (2500.0, Origin::Estimated));
    }

    #[test]
    fn misreads_have_reasons() {
        let no = |m: Measurements, putting| m.check(putting).unwrap_err();
        assert_eq!(no(Measurements::default(), false), Reject::NoBallData);
        assert_eq!(no(ball(0.0), false), Reject::NoBallData);
        let swing = Measurements { club_speed: Some(40.0), ..Default::default() };
        assert_eq!(no(swing, false), Reject::PracticeSwing);
        assert_eq!(no(ball(1.0), false), Reject::TooSlow);
        assert_eq!(no(ball(0.1), true), Reject::TooSlow);
        for v in [f64::NAN, f64::INFINITY, 300.0, -5.0] {
            assert_eq!(no(ball(v), false), Reject::Implausible("ball speed"));
        }
        let m = Measurements { angle: Some(f64::NAN), ..ball(50.0) };
        assert_eq!(no(m, false), Reject::Implausible("launch angle"));
        let m = Measurements { direction: Some(-90.0), ..ball(50.0) };
        assert_eq!(no(m, false), Reject::Implausible("start direction"));
    }

    #[test]
    fn putts_are_seen_without_being_told() {
        let low = |v, a| Measurements { angle: Some(a), ..ball(v) };
        let p = shot(low(2.0, 3.0));
        assert!(p.putt && p.reading().launch.spin < 100.0);
        assert!(!shot(low(50.0, 3.0)).putt && !shot(low(5.0, 30.0)).putt && !shot(ball(2.0)).putt);
        // A putting mat has no angle to tell, but it is only listened to on the green.
        assert!(rolls(&ball(2.0), 2.0, true));
    }

    #[test]
    fn odd_numbers_never_panic_or_escape() {
        let mut rng = fairwhirl_core::Rng::new(5);
        for _ in 0..20_000 {
            let mut v = || match rng.below(8) {
                0 => None,
                1 => Some(f64::NAN),
                2 => Some(f64::NEG_INFINITY),
                3 => Some(0.0),
                4 => Some(f64::MAX),
                5 => Some(f64::MIN_POSITIVE),
                _ => Some(rng.range(-200.0, 200.0)),
            };
            let m = Measurements {
                ball_speed: v(),
                angle: v(),
                direction: v(),
                spin: v().map(|x| x * 60.0),
                axis: v(),
                backspin: v().map(|x| x * 60.0),
                sidespin: v(),
                club_speed: v(),
                path: v(),
                face: v(),
                attack: v(),
                carry: v(),
                spin_estimated: false,
                more: {
                    let mut all = Measured::default();
                    Value::ALL.iter().for_each(|x| all.set(*x, v()));
                    all
                },
            };
            if m.check(false).is_ok() {
                let r = shot(m).reading();
                assert!(r.launch.plausible() && r.club_speed.is_finite(), "{m:?} {r:?}");
                let all = shot(m).numbers();
                assert!(Value::ALL.iter().filter_map(|v| all.get(*v)).all(|x| x.0.is_finite()), "{all:?}");
            }
        }
    }
}
