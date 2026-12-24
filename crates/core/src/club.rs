// SPDX-License-Identifier: Apache-2.0
use crate::{Launch, units::MPH};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Club {
    Driver,
    Wood3,
    Wood5,
    Hybrid4,
    Iron4,
    Iron5,
    Iron6,
    Iron7,
    Iron8,
    Iron9,
    Pitching,
    Gap,
    Sand,
    Lob,
    Putter,
}

pub struct ClubSpec {
    pub code: &'static str,
    pub name: &'static str,
    /// Ball speed of a full swing at power 1, mph.
    pub speed: f64,
    pub angle: f64,
    pub spin: f64,
    pub loft: f64,
    /// Shaft length, metres.
    pub length: f64,
}

impl Club {
    pub const ALL: [Club; 15] = [
        Club::Driver,
        Club::Wood3,
        Club::Wood5,
        Club::Hybrid4,
        Club::Iron4,
        Club::Iron5,
        Club::Iron6,
        Club::Iron7,
        Club::Iron8,
        Club::Iron9,
        Club::Pitching,
        Club::Gap,
        Club::Sand,
        Club::Lob,
        Club::Putter,
    ];

    /// Power 1 is a tour swing (see the sources in `flight`). Wedges below the
    /// pitching wedge follow the same trend.
    pub fn spec(self) -> ClubSpec {
        let s = |code, name, speed, angle, spin, loft, length| ClubSpec { code, name, speed, angle, spin, loft, length };
        match self {
            Club::Driver => s("1W", "Driver", 167.0, 10.9, 2686.0, 10.5, 1.14),
            Club::Wood3 => s("3W", "3 wood", 158.0, 9.8, 3655.0, 15.0, 1.09),
            Club::Wood5 => s("5W", "5 wood", 152.0, 10.4, 4350.0, 18.0, 1.07),
            Club::Hybrid4 => s("4H", "4 hybrid", 146.0, 10.8, 4437.0, 22.0, 1.02),
            Club::Iron4 => s("4i", "4 iron", 137.0, 11.4, 4836.0, 23.0, 0.98),
            Club::Iron5 => s("5i", "5 iron", 132.0, 12.1, 5361.0, 26.0, 0.97),
            Club::Iron6 => s("6i", "6 iron", 127.0, 14.1, 6231.0, 29.0, 0.95),
            Club::Iron7 => s("7i", "7 iron", 120.0, 16.3, 7097.0, 33.0, 0.94),
            Club::Iron8 => s("8i", "8 iron", 115.0, 18.1, 7998.0, 37.0, 0.93),
            Club::Iron9 => s("9i", "9 iron", 109.0, 20.4, 8647.0, 41.0, 0.91),
            Club::Pitching => s("PW", "Pitching wedge", 102.0, 24.2, 9304.0, 46.0, 0.90),
            Club::Gap => s("GW", "Gap wedge", 93.0, 26.5, 9700.0, 51.0, 0.90),
            Club::Sand => s("SW", "Sand wedge", 84.0, 29.5, 10100.0, 56.0, 0.89),
            Club::Lob => s("LW", "Lob wedge", 73.0, 33.5, 10300.0, 60.0, 0.89),
            Club::Putter => s("PT", "Putter", 20.0, 2.0, 50.0, 3.0, 0.86),
        }
    }
    pub fn code(self) -> &'static str {
        self.spec().code
    }
    pub fn name(self) -> &'static str {
        self.spec().name
    }
    pub fn is_wood(self) -> bool {
        matches!(self, Club::Driver | Club::Wood3 | Club::Wood5)
    }
    pub fn is_wedge(self) -> bool {
        matches!(self, Club::Pitching | Club::Gap | Club::Sand | Club::Lob)
    }
    /// Next longer (-1) or shorter (+1) club, stopping at the ends of the bag.
    pub fn step(self, by: i32) -> Club {
        let i = (self as i32 + by).clamp(0, Club::Lob as i32);
        Club::ALL[i as usize]
    }
    /// A clean full strike at a share of full power, for a golfer whose ball
    /// speed is `strength` times the tour figure.
    pub fn launch(self, power: f64, strength: f64) -> Launch {
        let s = self.spec();
        let p = power.clamp(0.0, 1.15);
        Launch {
            speed: s.speed * MPH * strength * p,
            // Soft swings launch a little higher and spin less.
            angle: s.angle + (1.0 - p).max(0.0) * 6.0,
            direction: 0.0,
            spin: s.spin * (0.35 + 0.65 * p.min(1.0)),
            axis: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_order_and_bounds() {
        assert_eq!(Club::Driver.step(-1), Club::Driver);
        assert_eq!(Club::Lob.step(1), Club::Lob);
        assert_eq!(Club::Iron7.step(1), Club::Iron8);
        for (i, c) in Club::ALL.iter().enumerate() {
            assert_eq!(*c as usize, i);
            assert!(c.launch(1.0, 1.0).plausible());
        }
    }
}
