// SPDX-License-Identifier: Apache-2.0
//! The text files of a course folder. Positions are metres east and north of the middle of the
//! property, headings are degrees from north, clockwise.

use fairwhirl_content::course::{CoverKind, Look, Setting, Shape, Sky};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The newest layout of a folder that this program knows.
pub const FORMAT: u32 = 1;

/// (east, north)
pub type At = [f64; 2];

/// `course.toml`
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct About {
    pub format: u32,
    pub id: String,
    pub name: String,
    /// Goes up with every change that players get.
    pub version: u32,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub blurb: String,
    #[serde(default)]
    pub setting: Setting,
    /// 1 easy to 5 hard.
    #[serde(default = "two")]
    pub difficulty: u8,
    #[serde(default)]
    pub altitude: f64,
    #[serde(default = "warm")]
    pub celsius: f64,
    /// Width and height of the drawing and of the inner heights.
    pub size: At,
    /// Fills of the drawing that are the creator's own: "#rrggbb" = "waste".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colours: BTreeMap<String, String>,
    #[serde(default, rename = "source", skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
}

fn two() -> u8 {
    2
}
fn warm() -> f64 {
    20.0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub what: String,
    pub author: String,
    pub licence: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub date: String,
}

/// `heights/heights.toml`
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heights {
    pub inner: Raw,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer: Option<Raw>,
    /// Finer pieces for greens, tees and bunkers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fine: Vec<Raw>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

/// Heights as whole numbers of 16 bits, low byte first, the first row in the north.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    pub file: String,
    /// Columns and rows. They lie on the corners, so 4097 for 4096 steps.
    pub points: [usize; 2],
    pub size: At,
    /// Metres for 0 and for 65535.
    pub low: f64,
    pub high: f64,
    #[serde(default)]
    pub middle: At,
}

/// Where a real place lies on the Earth.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub epsg: u32,
    /// The middle of the property in that grid.
    pub middle: At,
}

/// `holes.toml`
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holes {
    #[serde(default, rename = "hole")]
    pub holes: Vec<Hole>,
    #[serde(default, rename = "water", skip_serializing_if = "Vec::is_empty")]
    pub waters: Vec<Water>,
    /// Metres from the line of play to where it is out of bounds.
    #[serde(default = "beside")]
    pub beside: f64,
}

pub fn beside() -> f64 {
    85.0
}

/// What is left out is guessed from the drawing and the heights.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hole {
    pub number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub par: Option<u32>,
    /// Stroke index, 1 is the hardest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    /// Back, middle and front.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tees: Vec<At>,
    /// Where good shots end on the way to the green. The line of play is a smooth line through them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Vec<At>>,
    /// The middle of the green, or of this hole's half of a green that two holes share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub green: Option<At>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<At>,
    /// The way the back tee looks. Without it that is along the line of play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<f64>,
    /// The middle line of the fairway with half its width, for the mowing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fairway: Option<Vec<[f64; 3]>>,
}

/// A pond or a stream: any point inside it, and how high its water stands.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub at: At,
    /// 0 is the sea.
    pub level: f64,
}

/// `game.toml`: what only this game has.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub look: Look,
    /// Trees of the woods with their shares.
    #[serde(default)]
    pub scenery: Vec<(fairwhirl_content::Kind, f64)>,
    #[serde(default, rename = "hole")]
    pub holes: Vec<Scene>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub number: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tip: String,
    #[serde(default)]
    pub sky: Sky,
    /// Heading of the sun. Without it the game chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<f64>,
    /// Metres per second, and the heading it blows to.
    #[serde(default)]
    pub wind: At,
    /// (east, north, how many)
    #[serde(default)]
    pub crowd: Vec<(f64, f64, u32)>,
}

/// What a fill in the drawing stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum What {
    Rough,
    DeepRough,
    SemiRough,
    Path,
    Fairway,
    Tee,
    Green,
    Bunker,
    Water,
    /// Sand by the sea.
    Beach,
    /// Bare rock, on land and in the sea.
    Rock,
    /// White water: where waves break on rocks and in coves.
    Surf,
    /// Ground past the rough of the kind in game.toml.
    Waste,
    /// The edge of the course: a shape with the name `boundary`, whatever its fill.
    Bounds,
    /// Houses, roads and what the game does not need.
    Other,
}

impl What {
    pub const ALL: [(What, &str); 15] = [
        (What::Rough, "rough"),
        (What::DeepRough, "deep rough"),
        (What::SemiRough, "semi rough"),
        (What::Path, "path"),
        (What::Fairway, "fairway"),
        (What::Tee, "tee"),
        (What::Green, "green"),
        (What::Bunker, "bunker"),
        (What::Water, "water"),
        (What::Beach, "beach"),
        (What::Rock, "rock"),
        (What::Surf, "surf"),
        (What::Waste, "waste"),
        (What::Bounds, "boundary"),
        (What::Other, "other"),
    ];

    /// Colours of the program osm2svg4opcd by csites (MIT). See THIRD_PARTY.md.
    pub const FILLS: [(&str, What); 10] = [
        ("#a0e5b8", What::Tee),
        ("#bce5a4", What::Green),
        ("#43e561", What::Fairway),
        ("#36b74d", What::SemiRough),
        ("#278438", What::Rough),
        ("#164b20", What::DeepRough),
        ("#e5e5aa", What::Bunker),
        ("#0000c0", What::Water),
        ("#bebebb", What::Path),
        ("#fca328", What::Other),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|w| w.0 == self).map_or("other", |w| w.1)
    }
    pub fn named(s: &str) -> Option<Self> {
        Self::ALL.iter().find(|w| w.1 == s).map(|w| w.0)
    }
    /// Fills of our own for what has none there. They are named in course.toml.
    const OURS: [(&str, What); 4] =
        [("#f2e6c0", What::Beach), ("#8a8278", What::Rock), ("#e6f2f6", What::Surf), ("#c8a878", What::Waste)];

    /// The fill we write for it.
    pub fn fill(self) -> &'static str {
        Self::FILLS.iter().chain(&Self::OURS).find(|f| f.1 == self).map_or("#c8a878", |f| f.0)
    }
}

/// The kinds of ground past the rough, by their names in game.toml.
pub fn has_waste(c: CoverKind) -> bool {
    c != CoverKind::Grass
}
