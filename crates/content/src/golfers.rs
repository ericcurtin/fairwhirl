// SPDX-License-Identifier: Apache-2.0
use fairwhirl_core::{Club, swing::Skill};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SwingStyle {
    /// Compact and even.
    Smooth,
    /// Long, high and balanced.
    Elegant,
    /// A run-up and a slap.
    SlapShot,
}

/// Lines a golfer says, by moment. One is picked by chance.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Lines {
    pub hello: Vec<String>,
    pub tee: Vec<String>,
    pub pure: Vec<String>,
    pub bad: Vec<String>,
    pub water: Vec<String>,
    pub birdie: Vec<String>,
    pub bogey: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Golfer {
    pub id: String,
    pub name: String,
    pub title: String,
    pub home: String,
    pub bio: String,
    pub story: String,
    pub model: String,
    pub putter: String,
    pub style: SwingStyle,
    pub favourite: Club,
    /// Metres tall in the game.
    pub height: f64,
    /// Accent colour, sRGB.
    pub colour: (u8, u8, u8),
    /// At level 1 and at level 20.
    pub start: Skill,
    pub peak: Skill,
    pub lines: Lines,
}

pub const MAX_LEVEL: u32 = 20;

impl Golfer {
    pub fn skill(&self, level: u32) -> Skill {
        let t = (level.clamp(1, MAX_LEVEL) - 1) as f64 / (MAX_LEVEL - 1) as f64;
        let m = |a: f64, b: f64| a + (b - a) * t;
        let (a, b) = (&self.start, &self.peak);
        Skill {
            strength: m(a.strength, b.strength),
            control: m(a.control, b.control),
            spin: m(a.spin, b.spin),
            recovery: m(a.recovery, b.recovery),
            putting: m(a.putting, b.putting),
        }
    }
}

pub fn golfers() -> Vec<Golfer> {
    ron::from_str(include_str!("../data/golfers.ron")).unwrap_or_default()
}
