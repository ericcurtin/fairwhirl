// SPDX-License-Identifier: Apache-2.0
use fairwhirl_core::{Club, Launch, units::MPH};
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
}

/// One real shot, yielded once.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// The same shot always has the same id, also after a reconnect.
    pub id: u64,
    pub source: &'static str,
    pub device: String,
    /// The club that was set when it arrived.
    pub club: Club,
    /// A low-speed shot with the putter.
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
const MIN_PUTT: f64 = 0.2;
/// Faster than this with the putter in hand is no putt.
const MAX_PUTT: f64 = 13.0;

fn within(v: Option<f64>, lo: f64, hi: f64) -> Option<f64> {
    v.filter(|v| v.is_finite() && *v >= lo && *v <= hi)
}

impl Measurements {
    /// Refuse what cannot be a shot. Drop side values that make no sense, so
    /// that one bad number does not cost the player the shot.
    pub(crate) fn check(mut self, club: Club) -> Result<(f64, Self), Reject> {
        self.club_speed = within(self.club_speed, 0.1, 75.0);
        let speed = match self.ball_speed {
            Some(v) if !v.is_finite() || !(-0.001..=105.0).contains(&v) => return Err(Reject::Implausible("ball speed")),
            Some(v) if v > 0.001 => v,
            _ if self.club_speed.is_some() => return Err(Reject::PracticeSwing),
            _ => return Err(Reject::NoBallData),
        };
        if speed < if club == Club::Putter { MIN_PUTT } else { MIN_SPEED } {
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
        self.path = within(self.path, -45.0, 45.0);
        self.face = within(self.face, -60.0, 60.0);
        self.attack = within(self.attack, -30.0, 30.0);
        self.carry = within(self.carry, 0.0, 450.0);
        self.club_speed = self.club_speed.filter(|c| (0.4..=1.75).contains(&(speed / c)));
        Ok((speed, self))
    }
}

pub(crate) fn is_putt(club: Club, speed: f64) -> bool {
    club == Club::Putter && speed <= MAX_PUTT
}

/// Ball speed over club speed of a clean strike.
pub(crate) fn smash(club: Club) -> f64 {
    if club == Club::Putter { 1.6 } else { 1.49 - 0.0068 * (club.spec().loft - 10.5) }
}

impl Shot {
    /// The launch, with anything the monitor left out estimated from the ball
    /// speed and the club.
    pub fn reading(&self) -> Reading {
        let (m, spec) = (&self.measured, self.club.spec());
        let origin = |v: Option<f64>| if v.is_some() { Origin::Measured } else { Origin::Estimated };
        let usual = self.club.launch(self.ball_speed / (spec.speed * MPH), 1.0);
        let angle = m.angle.unwrap_or(usual.angle);
        // The ball starts mostly where the face points.
        let direction = m.direction.unwrap_or(match (m.face, m.path) {
            (Some(f), Some(p)) => 0.8 * f + 0.2 * p,
            (Some(f), None) => f,
            _ => 0.0,
        });
        // A higher launch than usual for the club comes with more spin.
        let spin = m.spin.unwrap_or_else(|| {
            let lift = if m.angle.is_some() { (angle / usual.angle).clamp(0.5, 1.6).sqrt() } else { 1.0 };
            usual.spin * if self.putt { 1.0 } else { lift }
        });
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
            club_speed: m.club_speed.unwrap_or(self.ball_speed / smash(self.club)),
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
        .iter()
        .fold(self, |h, v| h.num(v.map_or(u64::MAX, f64::to_bits)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(club: Club, m: Measurements) -> Shot {
        let (ball_speed, measured) = m.check(club).unwrap();
        Shot { id: 1, source: "t", device: "t".into(), club, putt: is_putt(club, ball_speed), ball_speed, measured }
    }
    fn ball(speed: f64) -> Measurements {
        Measurements { ball_speed: Some(speed), ..Default::default() }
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
        let r = shot(Club::Driver, m).reading();
        assert_eq!(r.launch, Launch { speed: 67.0, angle: 12.5, direction: -1.2, spin: 2800.0, axis: 4.0 });
        assert_eq!([r.angle, r.direction, r.spin, r.axis, r.club], [Origin::Measured; 5]);
    }

    #[test]
    fn ball_speed_alone_is_enough_for_every_club() {
        for club in Club::ALL {
            for share in [0.15, 0.5, 0.85, 1.0, 1.2] {
                let r = shot(club, ball(club.spec().speed * MPH * share)).reading();
                assert!(r.launch.plausible() && r.launch.angle > 0.0, "{club:?} {share} {r:?}");
                assert_eq!([r.angle, r.direction, r.spin, r.axis, r.club], [Origin::Estimated; 5]);
                assert!((1.0..=1.65).contains(&(r.launch.speed / r.club_speed)), "{club:?}");
            }
        }
        // A tour seven iron comes back as the club table has it.
        let spec = Club::Iron7.spec();
        let l = shot(Club::Iron7, ball(spec.speed * MPH)).reading().launch;
        assert!((l.angle - spec.angle).abs() < 0.1 && (l.spin - spec.spin).abs() < 10.0);
    }

    #[test]
    fn missing_axis_follows_face_and_path() {
        let m = |face, path| Measurements { face: Some(face), path: Some(path), ..ball(60.0) };
        let r = shot(Club::Driver, m(2.0, -2.0)).reading();
        assert!(r.launch.axis > 5.0 && r.launch.direction > 0.0 && r.axis == Origin::Estimated, "{r:?}");
        assert!(shot(Club::Driver, m(-2.0, 2.0)).reading().launch.axis < -5.0);
    }

    #[test]
    fn parts_make_total_spin() {
        let m = Measurements { backspin: Some(3000.0), sidespin: Some(-600.0), ..ball(60.0) };
        let r = shot(Club::Driver, m).reading();
        assert!((r.launch.spin - 3059.4).abs() < 0.1 && r.launch.axis < -11.0);
        assert_eq!((r.spin, r.axis), (Origin::Measured, Origin::Measured));
    }

    #[test]
    fn unseen_spin_and_club_are_estimated_not_fatal() {
        let m = Measurements { spin: Some(0.0), axis: Some(3.0), club_speed: Some(10.0), ..ball(60.0) };
        let s = shot(Club::Iron5, m);
        assert_eq!((s.measured.spin, s.measured.axis, s.measured.club_speed), (None, None, None));
        assert!(s.reading().launch.spin > 3000.0);
        let m = Measurements { spin: Some(2500.0), spin_estimated: true, ..ball(60.0) };
        let r = shot(Club::Driver, m).reading();
        assert_eq!((r.launch.spin, r.spin), (2500.0, Origin::Estimated));
    }

    #[test]
    fn misreads_have_reasons() {
        let no = |m: Measurements, c| m.check(c).unwrap_err();
        assert_eq!(no(Measurements::default(), Club::Driver), Reject::NoBallData);
        assert_eq!(no(ball(0.0), Club::Driver), Reject::NoBallData);
        let swing = Measurements { club_speed: Some(40.0), ..Default::default() };
        assert_eq!(no(swing, Club::Driver), Reject::PracticeSwing);
        assert_eq!(no(ball(1.0), Club::Sand), Reject::TooSlow);
        assert_eq!(no(ball(0.1), Club::Putter), Reject::TooSlow);
        for v in [f64::NAN, f64::INFINITY, 300.0, -5.0] {
            assert_eq!(no(ball(v), Club::Driver), Reject::Implausible("ball speed"));
        }
        let m = Measurements { angle: Some(f64::NAN), ..ball(50.0) };
        assert_eq!(no(m, Club::Driver), Reject::Implausible("launch angle"));
        let m = Measurements { direction: Some(-90.0), ..ball(50.0) };
        assert_eq!(no(m, Club::Driver), Reject::Implausible("start direction"));
    }

    #[test]
    fn putts_are_marked() {
        let p = shot(Club::Putter, ball(2.0));
        assert!(p.putt && p.reading().launch.angle < 10.0);
        assert!(!shot(Club::Putter, ball(50.0)).putt);
        assert!(!shot(Club::Lob, ball(5.0)).putt);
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
            };
            for club in [Club::Driver, Club::Putter, Club::Lob] {
                if m.check(club).is_ok() {
                    let r = shot(club, m).reading();
                    assert!(r.launch.plausible() && r.club_speed.is_finite(), "{m:?} {r:?}");
                }
            }
        }
    }
}
