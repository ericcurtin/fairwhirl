// SPDX-License-Identifier: Apache-2.0
//! The numbers of a real shot in words: the same on the course, on the page of the monitor and for each club.

use crate::app::SensorKind;
use fairwhirl_core::{
    Measured, Value,
    units::{FOOT, Units},
};

/// Not measured and not needed for the flight.
pub const MISSING: &str = "\u{2013}";
pub const ABOUT: &str = "\u{2248}";

/// The name, and a shorter one where there is little room.
pub fn name(v: Value) -> (&'static str, &'static str) {
    let one = |s| (s, s);
    match v {
        Value::Carry => one("Carry"),
        Value::Total => one("Total"),
        Value::Offline => one("Offline"),
        Value::BallSpeed => ("Ball speed", "Ball"),
        Value::Launch => ("Launch angle", "Launch"),
        Value::Direction => one("Direction"),
        Value::Spin => one("Spin"),
        Value::Axis => one("Spin axis"),
        Value::BackSpin => ("Back spin", "Back"),
        Value::SideSpin => ("Side spin", "Side"),
        Value::Apex => one("Apex"),
        Value::Landing => ("Landing angle", "Landing"),
        Value::OwnCarry => ("Monitor's carry", "Its carry"),
        Value::Marked => ("Ball type", "Ball type"),
        Value::ClubSpeed => ("Club speed", "Club"),
        Value::Smash => one("Smash"),
        Value::Attack => ("Attack angle", "Attack"),
        Value::Path => one("Club path"),
        Value::Face => one("Club face"),
        Value::FaceToPath => one("Face to path"),
        Value::Loft => ("Loft at impact", "Loft"),
        Value::Lie => ("Lie angle", "Lie"),
        Value::SpinLoft => one("Spin loft"),
        Value::ImpactSpeed => ("Speed at ball", "At ball"),
        Value::AfterSpeed => ("Speed after", "After"),
        Value::Closure => ("Face closing", "Closing"),
        Value::ImpactAcross => ("Hit, toe side", "Toe side"),
        Value::ImpactHigh => ("Hit, height", "Hit high"),
        Value::LowPoint => ("Low point", "Low"),
        Value::Plane => ("Swing plane", "Plane"),
        Value::PlaneSide => ("Swing direction", "Swing"),
        Value::Backswing => one("Backswing"),
        Value::Downswing => one("Downswing"),
        Value::Tempo => one("Tempo"),
        Value::FollowThrough => ("Follow-through", "Follow"),
    }
}

/// What it is counted in. Angles have their sign with them.
pub fn unit(v: Value, u: Units) -> &'static str {
    let yd = u == Units::Yards;
    match v {
        Value::Carry | Value::Total | Value::Offline | Value::OwnCarry => u.short(),
        Value::Apex => {
            if yd {
                "ft"
            } else {
                "m"
            }
        }
        Value::BallSpeed | Value::ClubSpeed | Value::ImpactSpeed | Value::AfterSpeed => {
            if yd {
                "mph"
            } else {
                "m/s"
            }
        }
        Value::Spin | Value::BackSpin | Value::SideSpin => "rpm",
        Value::Closure => "\u{b0}/s",
        Value::LowPoint => {
            if yd {
                "in"
            } else {
                "cm"
            }
        }
        Value::Backswing | Value::Downswing | Value::FollowThrough => "s",
        _ => "",
    }
}

/// So much to the right or to the left.
pub fn sided(v: f64, digits: usize) -> String {
    let r = format!("{:.digits$}", v.abs());
    if flat(&r) { "0".into() } else { format!("{r} {}", if v > 0.0 { "R" } else { "L" }) }
}

fn signed(v: f64, digits: usize) -> String {
    let r = format!("{:.digits$}", v.abs());
    let sign = if flat(&r) {
        ""
    } else if v > 0.0 {
        "+"
    } else {
        "\u{2212}"
    };
    format!("{sign}{r}")
}

fn flat(digits: &str) -> bool {
    digits.trim_matches(['0', '.']).is_empty()
}

/// A value without its unit.
pub fn bare(v: Value, x: f64, u: Units) -> String {
    let yd = u == Units::Yards;
    match v {
        Value::Carry | Value::Total | Value::OwnCarry => format!("{:.0}", u.distance(x)),
        Value::Offline => sided(u.distance(x), 0),
        Value::Apex => format!("{:.0}", if yd { x / FOOT } else { x }),
        Value::BallSpeed | Value::ClubSpeed | Value::ImpactSpeed | Value::AfterSpeed => {
            u.speed(x).split(' ').next().unwrap_or_default().into()
        }
        Value::Spin | Value::BackSpin | Value::Closure => format!("{x:.0}"),
        Value::SideSpin => sided(x, 0),
        Value::Direction | Value::Axis | Value::Path | Value::Face | Value::FaceToPath | Value::PlaneSide => sided(x, 1),
        Value::Launch | Value::Loft | Value::SpinLoft | Value::Plane => format!("{x:.1}\u{b0}"),
        Value::Landing => format!("{x:.0}\u{b0}"),
        Value::Attack | Value::Lie => format!("{}\u{b0}", signed(x, 1)),
        Value::ImpactAcross | Value::ImpactHigh => signed(x, 1),
        Value::LowPoint => signed(if yd { x / FOOT * 12.0 } else { x * 100.0 }, 1),
        Value::Smash | Value::Backswing | Value::Downswing | Value::FollowThrough => format!("{x:.2}"),
        Value::Tempo => format!("{x:.1} : 1"),
        Value::Marked => if x > 0.5 { "Marked" } else { "Plain" }.into(),
    }
}

/// With its unit.
pub fn whole(v: Value, x: f64, u: Units) -> String {
    match unit(v, u) {
        "" => bare(v, x, u),
        unit => format!("{} {unit}", bare(v, x, u)),
    }
}

/// The name of a number with the unit of what stands above it.
pub fn label(v: Value, u: Units, short: bool) -> String {
    let (long, brief) = name(v);
    let name = if short { brief } else { long };
    match unit(v, u) {
        "" => name.into(),
        unit => format!("{name}, {unit}"),
    }
}

/// The value as it stands on the screen: a guess is said to be one, and what is missing is missing.
pub fn say(all: &Measured, v: Value, words: impl Fn(Value, f64) -> String) -> String {
    match all.get(v) {
        Some((x, guess)) => format!("{}{}", if guess { ABOUT } else { "" }, words(v, x)),
        None => MISSING.into(),
    }
}

/// What a monitor of this kind may send, or what follows from it.
pub fn sent(k: SensorKind, v: Value) -> bool {
    use Value::*;
    let other = matches!(
        v,
        OwnCarry
            | Loft
            | Lie
            | SpinLoft
            | ImpactSpeed
            | AfterSpeed
            | Closure
            | ImpactAcross
            | ImpactHigh
            | LowPoint
            | Plane
            | PlaneSide
    );
    let timed = matches!(v, Backswing | Downswing | Tempo | FollowThrough | Marked);
    match k {
        SensorKind::R10 | SensorKind::Simulated | SensorKind::Off => !other,
        SensorKind::OpenConnect => !timed && !matches!(v, SpinLoft | AfterSpeed | LowPoint | Plane | PlaneSide),
        _ => !timed && !matches!(v, Lie | ImpactSpeed | Closure),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        let u = Units::Yards;
        for (v, x, want) in [
            (Value::Attack, -3.46, "\u{2212}3.5\u{b0}"),
            (Value::Attack, 2.0, "+2.0\u{b0}"),
            (Value::Attack, -0.01, "0.0\u{b0}"),
            (Value::FaceToPath, 3.5, "3.5 R"),
            (Value::Path, -2.0, "2.0 L"),
            (Value::Path, 0.02, "0"),
            (Value::Tempo, 3.04, "3.0 : 1"),
            (Value::Backswing, 0.75, "0.75 s"),
            (Value::BackSpin, 2789.35, "2789 rpm"),
            (Value::Marked, 1.0, "Marked"),
            (Value::LowPoint, 0.0508, "+2.0 in"),
            (Value::Apex, 30.48, "100 ft"),
        ] {
            assert_eq!(whole(v, x, u), want, "{v:?}");
        }
        let mut m = Measured::default();
        assert_eq!(say(&m, Value::Attack, |v, x| bare(v, x, u)), MISSING);
        m.guess(Value::Spin, 2600.0);
        assert_eq!(say(&m, Value::Spin, |v, x| bare(v, x, u)), "\u{2248}2600");
        assert_eq!(label(Value::BallSpeed, Units::Metres, true), "Ball, m/s");
    }
}
