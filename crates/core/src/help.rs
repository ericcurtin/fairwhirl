// SPDX-License-Identifier: Apache-2.0
//! Help for real balls. Off unless somebody wants it, always marked, and never a record.

use crate::{Launch, Surface, ground::Lies};
use serde::{Deserialize, Serialize};

/// What is done to a ball after it was measured, for one player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Help {
    pub curve: Curve,
    pub power: Power,
    /// Putts a little off line are pulled straight.
    pub putts: bool,
    /// What rough and sand cost, if not what is set for everybody.
    pub lies: Option<Lies>,
}

/// How much of the curve is taken away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    Off,
    Half,
    Most,
}

/// How much faster the ball leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    #[default]
    Off,
    Some,
    More,
}

impl Curve {
    pub const ALL: [Curve; 3] = [Curve::Off, Curve::Half, Curve::Most];

    pub fn label(self) -> &'static str {
        match self {
            Curve::Off => "As hit",
            Curve::Half => "Half",
            Curve::Most => "Hardly any",
        }
    }
    /// The share that stays.
    pub fn stays(self) -> f64 {
        match self {
            Curve::Off => 1.0,
            Curve::Half => 0.5,
            Curve::Most => 0.2,
        }
    }
}

impl Power {
    pub const ALL: [Power; 3] = [Power::Off, Power::Some, Power::More];

    pub fn label(self) -> &'static str {
        match self {
            Power::Off => "As hit",
            Power::Some => "10 % more",
            Power::More => "20 % more",
        }
    }
    /// Ball speed beside what was measured.
    pub fn times(self) -> f64 {
        match self {
            Power::Off => 1.0,
            Power::Some => 1.1,
            Power::More => 1.2,
        }
    }
}

/// Degrees that a putt is pulled straight, at most.
pub const PULLED: f64 = 2.0;

impl Help {
    pub fn any(&self) -> bool {
        *self != Help::default()
    }
    /// How a ball flies that was measured like this: with what the ground takes, which is `lies` for everybody.
    pub fn play(&self, l: Launch, lie: Surface, lies: Lies, putt: bool) -> Launch {
        let mut l = self.lies.unwrap_or(lies).play(l, lie);
        if putt {
            if self.putts {
                l.direction -= l.direction.clamp(-PULLED, PULLED);
            }
            return l;
        }
        l.axis *= self.curve.stays();
        l.speed *= self.power.times();
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIT: Launch = Launch { speed: 60.0, angle: 14.0, direction: 3.0, spin: 4000.0, axis: 10.0 };

    #[test]
    fn a_ball_without_help_flies_as_measured() {
        for lie in Surface::ALL {
            for lies in Lies::ALL {
                for putt in [false, true] {
                    assert_eq!(Help::default().play(HIT, lie, lies, putt), lies.play(HIT, lie));
                }
            }
        }
        assert!(!Help::default().any());
    }

    #[test]
    fn help_does_what_it_says_and_nothing_else() {
        let with = |h: Help, putt| h.play(HIT, Surface::Rough, Lies::Off, putt);
        assert_eq!(with(Help { curve: Curve::Half, ..Help::default() }, false), Launch { axis: 5.0, ..HIT });
        assert_eq!(with(Help { power: Power::Some, ..Help::default() }, false), Launch { speed: 60.0 * 1.1, ..HIT });
        let putts = Help { putts: true, ..Help::default() };
        assert_eq!(with(putts, false), HIT);
        assert_eq!(with(putts, true), Launch { direction: 1.0, ..HIT }, "two degrees at most");
        let left = putts.play(Launch { direction: -1.4, ..HIT }, Surface::Green, Lies::Off, true);
        assert_eq!(left.direction, 0.0);
        // A long drive has help only in the air.
        let all = Help { curve: Curve::Most, power: Power::More, putts: true, lies: None };
        assert_eq!(all.play(HIT, Surface::Green, Lies::Realistic, true), Launch { direction: 1.0, ..HIT });
    }

    #[test]
    fn the_ground_costs_one_player_less_than_another() {
        let light = Help { lies: Some(Lies::Off), ..Help::default() };
        assert_eq!(light.play(HIT, Surface::Sand, Lies::Realistic, false), HIT);
        assert!(Help::default().play(HIT, Surface::Sand, Lies::Realistic, false).speed < 50.0);
        assert!(light.any());
    }
}
