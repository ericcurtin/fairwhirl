// SPDX-License-Identifier: Apache-2.0
use alloc::{format, string::String};
use serde::{Deserialize, Serialize};

pub const YARD: f64 = 0.9144;
pub const FOOT: f64 = 0.3048;
pub const MPH: f64 = 0.44704;
pub const RPM: f64 = core::f64::consts::TAU / 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Yards,
    Metres,
}

impl Units {
    pub fn distance(self, metres: f64) -> f64 {
        match self {
            Units::Yards => metres / YARD,
            Units::Metres => metres,
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Units::Yards => "yd",
            Units::Metres => "m",
        }
    }
    /// Putts read better in feet than in yards.
    pub fn putt(self, metres: f64) -> String {
        match self {
            Units::Yards => format!("{:.0} ft", metres / FOOT),
            Units::Metres => format!("{metres:.1} m"),
        }
    }
    pub fn speed(self, mps: f64) -> String {
        match self {
            Units::Yards => format!("{:.0} mph", mps / MPH),
            Units::Metres => format!("{mps:.1} m/s"),
        }
    }
}
