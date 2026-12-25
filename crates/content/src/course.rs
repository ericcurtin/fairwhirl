// SPDX-License-Identifier: Apache-2.0
//! Courses as authored text. Each hole has its own frame: the tee is at the
//! origin, `x` is metres to the right and `d` metres ahead. World z is `-d`.
//! Heights are metres above the sea.

use serde::Deserialize;

/// A point seen from the tee: (right, ahead).
pub type At = (f64, f64);

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    pub id: String,
    pub name: String,
    pub place: String,
    pub blurb: String,
    /// 1 easy to 5 hard.
    pub difficulty: u8,
    pub altitude: f64,
    pub celsius: f64,
    pub holes: Vec<Hole>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Sky {
    #[default]
    Day,
    Bright,
    Gold,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hole {
    pub name: String,
    pub par: u32,
    /// Stroke index, 1 is the hardest.
    pub index: u32,
    /// Shown by the caddie on the tee.
    pub tip: String,
    /// Fairway centre with its half width: (right, ahead, half width).
    pub fairway: Vec<(f64, f64, f64)>,
    /// Ground height by distance along the hole: (along, height).
    pub rise: Vec<(f64, f64)>,
    pub green: Green,
    #[serde(default)]
    pub bunkers: Vec<Bunker>,
    #[serde(default)]
    pub ponds: Vec<Pond>,
    /// Closed outlines of the sea.
    #[serde(default)]
    pub sea: Vec<Vec<At>>,
    /// Places where the coast is a beach, not a cliff: (right, ahead, radius).
    #[serde(default)]
    pub beaches: Vec<(f64, f64, f64)>,
    /// Hills and hollows: (right, ahead, radius, height).
    #[serde(default)]
    pub hills: Vec<(f64, f64, f64, f64)>,
    #[serde(default)]
    pub woods: Vec<Wood>,
    #[serde(default)]
    pub rows: Vec<Row>,
    #[serde(default)]
    pub sites: Vec<Site>,
    #[serde(default)]
    pub path: Vec<At>,
    /// Where people stand: (right, ahead, how many).
    #[serde(default)]
    pub crowd: Vec<(f64, f64, u32)>,
    #[serde(default)]
    pub sky: Sky,
    /// Usual wind, m/s, and where it blows to, degrees right of straight ahead.
    #[serde(default)]
    pub wind: (f64, f64),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Green {
    pub at: At,
    /// Half width and half depth.
    pub size: At,
    #[serde(default)]
    pub turn: f64,
    /// Height above the land around it.
    #[serde(default)]
    pub lift: f64,
    /// Percent of fall, and the way it falls in degrees right of straight ahead.
    pub tilt: (f64, f64),
    /// Swells on the green: (right, ahead, radius, height) from its middle.
    #[serde(default)]
    pub swells: Vec<(f64, f64, f64, f64)>,
    /// Pins from the middle.
    pub pins: Vec<At>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Bunker(pub f64, pub f64, pub f64, pub f64, pub f64, pub f64);

impl Bunker {
    pub fn at(&self) -> At {
        (self.0, self.1)
    }
    /// Half width and half depth.
    pub fn size(&self) -> At {
        (self.2, self.3)
    }
    pub fn turn(&self) -> f64 {
        self.4
    }
    pub fn depth(&self) -> f64 {
        self.5
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pond {
    pub level: f64,
    pub edge: Vec<At>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
pub enum Kind {
    Pine,
    Cypress,
    Olive,
    Oak,
    Palm,
    Citrus,
    Jacaranda,
    Oleander,
    Blossom,
    Bougainvillea,
    Lavender,
    Bush,
    Agave,
    Pear,
    Flowers,
    Reeds,
    DryGrass,
    Hedge,
}

/// The parts of a plant the ball can hit, metres at scale 1.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub height: f64,
    pub crown: f64,
    /// Height where leaves begin.
    pub base: f64,
    pub trunk: f64,
    /// 0 is airy, 1 is thick.
    pub leaves: f64,
}

impl Kind {
    pub const ALL: [Kind; 18] = [
        Kind::Pine,
        Kind::Cypress,
        Kind::Olive,
        Kind::Oak,
        Kind::Palm,
        Kind::Citrus,
        Kind::Jacaranda,
        Kind::Oleander,
        Kind::Blossom,
        Kind::Bougainvillea,
        Kind::Lavender,
        Kind::Bush,
        Kind::Agave,
        Kind::Pear,
        Kind::Flowers,
        Kind::Reeds,
        Kind::DryGrass,
        Kind::Hedge,
    ];
    pub fn build(self) -> Build {
        let b = |height, crown, base, trunk, leaves| Build { height, crown, base, trunk, leaves };
        match self {
            Kind::Pine => b(13.0, 5.2, 8.5, 0.32, 0.8),
            Kind::Cypress => b(12.0, 1.3, 0.8, 0.22, 1.0),
            Kind::Olive => b(5.5, 2.9, 1.8, 0.28, 0.7),
            Kind::Oak => b(10.0, 4.6, 2.8, 0.38, 0.9),
            Kind::Palm => b(9.5, 2.6, 7.2, 0.24, 0.5),
            Kind::Citrus => b(4.0, 1.8, 1.0, 0.14, 0.8),
            Kind::Jacaranda => b(9.0, 4.4, 3.0, 0.28, 0.7),
            Kind::Oleander => b(3.0, 1.7, 0.3, 0.10, 0.7),
            Kind::Blossom => b(6.0, 2.9, 1.8, 0.18, 0.6),
            Kind::Bougainvillea => b(2.6, 2.0, 0.1, 0.0, 0.7),
            Kind::Lavender => b(0.7, 0.5, 0.0, 0.0, 0.2),
            Kind::Bush => b(1.4, 1.1, 0.0, 0.0, 0.6),
            Kind::Agave => b(1.3, 1.0, 0.0, 0.0, 0.2),
            Kind::Pear => b(1.8, 1.0, 0.0, 0.0, 0.4),
            Kind::Flowers => b(0.6, 0.9, 0.0, 0.0, 0.1),
            Kind::Reeds => b(1.8, 0.7, 0.0, 0.0, 0.2),
            Kind::DryGrass => b(0.8, 0.5, 0.0, 0.0, 0.1),
            Kind::Hedge => b(1.1, 0.7, 0.0, 0.0, 0.7),
        }
    }
    pub fn is_tree(self) -> bool {
        self as u8 <= Kind::Blossom as u8
    }
    /// Model names start with this.
    pub fn file(self) -> &'static str {
        match self {
            Kind::Pine => "pine",
            Kind::Cypress => "cypress",
            Kind::Olive => "olive",
            Kind::Oak => "oak",
            Kind::Palm => "datepalm",
            Kind::Citrus => "citrus",
            Kind::Jacaranda => "jacaranda",
            Kind::Oleander => "oleander",
            Kind::Blossom => "blossom",
            Kind::Bougainvillea => "bougainvillea",
            Kind::Lavender => "lavender",
            Kind::Bush => "bush",
            Kind::Agave => "agave",
            Kind::Pear => "pricklypear",
            Kind::Flowers => "flowerbed",
            Kind::Reeds => "reeds",
            Kind::DryGrass => "drygrass",
            Kind::Hedge => "hedge",
        }
    }
}

/// A loose group of plants inside an ellipse.
#[derive(Clone, Debug, Deserialize)]
pub struct Wood {
    pub mix: Vec<Kind>,
    pub at: At,
    pub size: At,
    #[serde(default)]
    pub turn: f64,
    pub n: u32,
}

/// Plants in a line.
#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    pub kind: Kind,
    pub from: At,
    pub to: At,
    pub gap: f64,
}

/// A building or prop: model name, where, turn in degrees, scale.
#[derive(Clone, Debug, Deserialize)]
pub struct Site(pub String, pub f64, pub f64, pub f64, pub f64);

pub const COURSES: &[&str] = &[include_str!("../data/porto_velara.ron")];

pub fn load(text: &str) -> Result<Course, String> {
    let c: Course = ron::from_str(text).map_err(|e| e.to_string())?;
    if c.holes.is_empty() || c.holes.iter().any(|h| h.fairway.len() < 2 || h.green.pins.is_empty() || h.rise.is_empty()) {
        return Err(format!("{}: a hole is incomplete", c.name));
    }
    Ok(c)
}

/// All courses in the game. The text is checked by tests, so this cannot fail in a release.
pub fn courses() -> Vec<Course> {
    COURSES.iter().filter_map(|t| load(t).ok()).collect()
}
