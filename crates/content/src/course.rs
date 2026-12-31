// SPDX-License-Identifier: Apache-2.0
//! Courses as authored text. Each hole has its own frame: the tee is at the
//! origin, `x` is metres to the right and `d` metres ahead. World z is `-d`.
//! Heights are metres above the sea.

use crate::pack::Packed;
pub use crate::pack::Source;
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use serde::{Deserialize, Serialize};

/// A point seen from the tee: (right, ahead).
pub type At = (f64, f64);

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    #[serde(default)]
    pub setting: Setting,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub look: Look,
    /// Trees beyond the hole, with their shares. Empty takes those of the setting.
    #[serde(default)]
    pub scenery: Vec<(Kind, f64)>,
    pub holes: Vec<Hole>,
    /// Goes up with every change of a packed course.
    #[serde(default)]
    pub version: u32,
    /// The land of a packed course. Without it every hole has a land of its own by the formula.
    #[serde(skip)]
    pub pack: Option<Packed>,
}

impl Course {
    /// Metres from each tee of a hole to its green.
    pub fn lengths(&self, hole: usize) -> [f64; 3] {
        let land = crate::terrain::Land::new(&self.holes[hole], crate::hole_seed(self, hole));
        let axis = land.axis();
        core::array::from_fn(|i| axis.length() - axis.near(land.tees()[i].at).along)
    }
}

/// The kind of country a course lies in. It chooses ground pictures, colours and defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Setting {
    #[default]
    Coast,
    Links,
    Parkland,
    Desert,
    Alpine,
    Island,
    Autumn,
    Lava,
    Heath,
    Lakes,
}

impl Setting {
    pub const ALL: [Setting; 10] = [
        Setting::Coast,
        Setting::Links,
        Setting::Parkland,
        Setting::Desert,
        Setting::Alpine,
        Setting::Island,
        Setting::Autumn,
        Setting::Lava,
        Setting::Heath,
        Setting::Lakes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Setting::Coast => "Sunny coast",
            Setting::Links => "Links",
            Setting::Parkland => "Parkland",
            Setting::Desert => "Desert",
            Setting::Alpine => "Mountains",
            Setting::Island => "Tropical island",
            Setting::Autumn => "Autumn woods",
            Setting::Lava => "Lava coast",
            Setting::Heath => "Heathland",
            Setting::Lakes => "Lakes",
        }
    }

    /// How the land is shaped where the course does not say.
    fn shape(self) -> Shape {
        let s = |relief, dunes, roll, cover, thick| Shape {
            relief: Some(relief),
            dunes: Some(dunes),
            roll: Some(roll),
            cover: Some(cover),
            thick: Some(thick),
        };
        let bare = |k, from| Cover { kind: k, from };
        match self {
            Setting::Coast => s(1.0, 0.0, 1.0, Cover::default(), 0.42),
            Setting::Links => s(0.35, 5.5, 1.7, Cover::default(), -0.35),
            Setting::Parkland => s(0.7, 0.0, 0.8, Cover::default(), 0.55),
            Setting::Desert => s(0.6, 1.2, 0.8, bare(CoverKind::Sand, 7.0), 0.12),
            Setting::Alpine => s(1.7, 0.0, 1.0, Cover::default(), 0.60),
            Setting::Island => s(0.8, 0.8, 0.8, Cover::default(), 0.66),
            Setting::Autumn => s(1.0, 0.0, 1.0, bare(CoverKind::Leaves, 16.0), 0.70),
            Setting::Lava => s(0.9, 2.2, 1.0, bare(CoverKind::Lava, 9.0), -0.10),
            Setting::Heath => s(0.6, 1.0, 1.2, bare(CoverKind::Heather, 9.0), 0.22),
            Setting::Lakes => s(0.6, 0.0, 0.8, Cover::default(), 0.48),
        }
    }

    fn scenery(self) -> Vec<(Kind, f64)> {
        use Kind::*;
        match self {
            Setting::Coast => vec![(Pine, 0.34), (Oak, 0.28), (Olive, 0.16), (Cypress, 0.15), (Jacaranda, 0.07)],
            Setting::Links => vec![(Gorse, 0.7), (Thorn, 0.3)],
            Setting::Parkland => vec![(Beech, 0.4), (Linden, 0.3), (Oak, 0.25), (Poplar, 0.05)],
            Setting::Desert => vec![(Saguaro, 0.35), (Paloverde, 0.25), (Ocotillo, 0.2), (Joshua, 0.2)],
            Setting::Alpine => vec![(Spruce, 0.72), (Larch, 0.2), (Birch, 0.08)],
            Setting::Island => vec![(Coconut, 0.45), (Treefern, 0.2), (Frangipani, 0.15), (Banana, 0.2)],
            Setting::Autumn => vec![(MapleRed, 0.3), (MapleGold, 0.35), (Aspen, 0.2), (Spruce, 0.15)],
            Setting::Lava => vec![(Ohia, 0.6), (Treefern, 0.4)],
            Setting::Heath => vec![(Scots, 0.6), (Birch, 0.4)],
            Setting::Lakes => vec![(Alder, 0.35), (Birch, 0.25), (Willow, 0.15), (Spruce, 0.25)],
        }
    }
}

/// What lies past the rough.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverKind {
    /// Long grass with dry patches.
    #[default]
    Grass,
    /// Firm desert sand. The ball runs, and can be played.
    Sand,
    /// Fallen leaves on short grass: the ball sits in them.
    Leaves,
    /// Broken lava. Hard and mean.
    Lava,
    /// Deep heather.
    Heather,
    /// Soft moss over lava.
    Moss,
    /// Dry pine needles: firm and clean to play from.
    Needles,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cover {
    pub kind: CoverKind,
    /// Metres from the fairway where it begins.
    pub from: f64,
}

impl Default for Cover {
    fn default() -> Self {
        Self { kind: CoverKind::Grass, from: 14.0 }
    }
}

/// How the land of a whole course is shaped. What is left out comes from the setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shape {
    /// How hilly the wild land is, 1 is usual.
    pub relief: Option<f64>,
    /// Height of dune ridges beside the holes, metres.
    pub dunes: Option<f64>,
    /// How rumpled the fairways are, 1 is usual.
    pub roll: Option<f64>,
    pub cover: Option<Cover>,
    /// How thick the woods beyond the hole are: -0.5 bare, 0.4 usual, 0.8 forest.
    pub thick: Option<f64>,
}

/// The same with nothing left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Country {
    pub relief: f64,
    pub dunes: f64,
    pub roll: f64,
    pub cover: Cover,
    pub thick: f64,
}

impl Default for Country {
    fn default() -> Self {
        Country::of(Setting::Coast, Shape::default())
    }
}

impl Country {
    fn of(setting: Setting, own: Shape) -> Self {
        let d = setting.shape();
        Self {
            relief: own.relief.or(d.relief).unwrap_or(1.0),
            dunes: own.dunes.or(d.dunes).unwrap_or(0.0),
            roll: own.roll.or(d.roll).unwrap_or(1.0),
            cover: own.cover.or(d.cover).unwrap_or_default(),
            thick: own.thick.or(d.thick).unwrap_or(0.42),
        }
    }
}

/// How the fairways are mown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mowing {
    /// Bands along the hole.
    #[default]
    Bands,
    /// Diamonds from two crossing directions.
    Cross,
    /// One half up, the other half down.
    Halves,
    /// No pattern, as sheep would leave it.
    Plain,
}

/// Red, green and blue factors on a colour. 1 leaves it as it is.
pub type Tint = (f32, f32, f32);

/// How a course looks where it differs from its setting. Only for the eye.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    pub mowing: Option<Mowing>,
    pub fairway: Option<Tint>,
    pub rough: Option<Tint>,
    pub sand: Option<Tint>,
    pub rock: Option<Tint>,
    /// Colour of what lies past the rough.
    pub cover: Option<Tint>,
    pub path: Option<Tint>,
    /// How strongly the rock is layered, 1 is usual.
    pub bands: Option<f32>,
    /// How much the steep faces of bunkers and the banks of ponds and streams are walls of stacked turf.
    pub turf: Option<f32>,
    /// Colour of shallow and of deep water, sea first and then ponds. Linear light.
    pub sea: Option<(Tint, Tint)>,
    pub pond: Option<(Tint, Tint)>,
    /// How soon the bottom of the sea is lost from sight, 1 is usual, cold seas have 3.
    pub murk: Option<f32>,
    /// Factor on the colour of the haze, and on how far one sees.
    pub haze: Option<(Tint, f32)>,
    /// Snow lies above this height, metres.
    pub snow: Option<f32>,
    /// Other pictures for the ground: (layer, file).
    pub ground: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sky {
    #[default]
    Day,
    Bright,
    /// Low evening sun.
    Gold,
    /// Large white clouds, fresh.
    Cloud,
    /// Soft light, no sun.
    Grey,
    /// Pink and cool, just after sunrise.
    Dawn,
    /// Violet, after sunset.
    Dusk,
    /// Dark clouds with a hole for the sun.
    Storm,
    /// White heat.
    Haze,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// Flat-topped rocks with steep sides, the same way.
    #[serde(default)]
    pub mesas: Vec<(f64, f64, f64, f64)>,
    /// Volcanoes, the same way.
    #[serde(default)]
    pub cones: Vec<(f64, f64, f64, f64)>,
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
    /// Where it lies on the property of a packed course.
    #[serde(default)]
    pub place: Option<Place>,
    /// Where the sun stands, degrees right of straight ahead. Without it, on the side away from the sea.
    #[serde(default)]
    pub sun: Option<f64>,
    /// More greens to aim at, the nearest first. Only the range has them. Left out of a packed course,
    /// so that older games read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Green>,
    /// Half width and half depth of the back tee where it is not a usual one. There is no other tee then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tee: Option<At>,
    /// A level place low by the sea, mown like a tee: (right, ahead, half width, half depth, height).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledge: Option<(f64, f64, f64, f64, f64)>,
    /// Taken from the course when it is read.
    #[serde(skip)]
    pub country: Country,
    #[serde(skip)]
    pub scenery: Vec<(Kind, f64)>,
}

/// A hole of a packed course. Its fields are still in the frame of the hole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Of the back tee: metres east and north of the middle of the property.
    pub at: At,
    /// Degrees from north, clockwise.
    pub heading: f64,
    /// Back, middle and front.
    pub tees: Vec<At>,
    /// Points on the line of play between tee and green.
    pub via: Vec<At>,
    /// Metres from the line of play to where it is out of bounds.
    pub beside: f64,
}

impl Hole {
    /// What grows between the trees of dry country.
    pub fn undergrowth(&self) -> Option<Kind> {
        self.scenery.iter().any(|s| s.0 == Kind::Olive).then_some(Kind::Bush)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pond {
    pub level: f64,
    pub edge: Vec<At>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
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
    Gorse,
    Marram,
    Heather,
    Thorn,
    Beech,
    Linden,
    Willow,
    Poplar,
    Rhododendron,
    Fern,
    Saguaro,
    Barrel,
    Cholla,
    Ocotillo,
    Joshua,
    Paloverde,
    Sage,
    Spruce,
    Larch,
    Birch,
    Meadow,
    Coconut,
    Banana,
    Hibiscus,
    Frangipani,
    Treefern,
    Jungle,
    MapleRed,
    MapleGold,
    Aspen,
    Sumac,
    Leaves,
    Moss,
    Lupin,
    Ohia,
    Scots,
    Bracken,
    Alder,
    Iris,
    /// Broad, dark and flat on top, bent by the wind of a cold coast.
    WindCypress,
    CoastPine,
    CoastScrub,
    IcePlant,
    /// Tall straight palm with a round head, for warm lowlands and pools in the desert.
    CabbagePalm,
    /// Crooked, open pine of dry cliffs.
    GreyPine,
    Eucalyptus,
    Creosote,
    Mesquite,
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

impl Build {
    /// Leaves from the ground up, higher than the grass.
    pub fn bushy(&self) -> bool {
        self.base < 0.5 && self.crown >= 1.0 && self.leaves > 0.3 && self.height < 5.0
    }
}

impl Kind {
    pub const ALL: [Kind; 66] = [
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
        Kind::Gorse,
        Kind::Marram,
        Kind::Heather,
        Kind::Thorn,
        Kind::Beech,
        Kind::Linden,
        Kind::Willow,
        Kind::Poplar,
        Kind::Rhododendron,
        Kind::Fern,
        Kind::Saguaro,
        Kind::Barrel,
        Kind::Cholla,
        Kind::Ocotillo,
        Kind::Joshua,
        Kind::Paloverde,
        Kind::Sage,
        Kind::Spruce,
        Kind::Larch,
        Kind::Birch,
        Kind::Meadow,
        Kind::Coconut,
        Kind::Banana,
        Kind::Hibiscus,
        Kind::Frangipani,
        Kind::Treefern,
        Kind::Jungle,
        Kind::MapleRed,
        Kind::MapleGold,
        Kind::Aspen,
        Kind::Sumac,
        Kind::Leaves,
        Kind::Moss,
        Kind::Lupin,
        Kind::Ohia,
        Kind::Scots,
        Kind::Bracken,
        Kind::Alder,
        Kind::Iris,
        Kind::WindCypress,
        Kind::CoastPine,
        Kind::CoastScrub,
        Kind::IcePlant,
        Kind::CabbagePalm,
        Kind::GreyPine,
        Kind::Eucalyptus,
        Kind::Creosote,
        Kind::Mesquite,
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
            Kind::Gorse => b(1.7, 1.4, 0.0, 0.0, 0.7),
            Kind::Marram => b(0.9, 0.6, 0.0, 0.0, 0.15),
            Kind::Heather => b(0.45, 0.6, 0.0, 0.0, 0.15),
            Kind::Thorn => b(4.2, 2.4, 1.2, 0.16, 0.7),
            Kind::Beech => b(17.0, 6.2, 4.0, 0.5, 0.9),
            Kind::Linden => b(15.0, 4.6, 3.0, 0.42, 0.9),
            Kind::Willow => b(10.0, 5.0, 1.6, 0.45, 0.7),
            Kind::Poplar => b(19.0, 1.8, 1.0, 0.35, 0.8),
            Kind::Rhododendron => b(2.6, 2.1, 0.2, 0.0, 0.8),
            Kind::Fern => b(0.9, 0.8, 0.0, 0.0, 0.15),
            Kind::Saguaro => b(6.5, 0.9, 0.8, 0.28, 0.3),
            Kind::Barrel => b(0.8, 0.5, 0.0, 0.0, 0.2),
            Kind::Cholla => b(1.5, 0.8, 0.0, 0.0, 0.4),
            Kind::Ocotillo => b(4.0, 1.5, 0.3, 0.1, 0.1),
            Kind::Joshua => b(5.5, 2.0, 2.2, 0.25, 0.5),
            Kind::Paloverde => b(5.5, 3.0, 1.6, 0.16, 0.4),
            Kind::Sage => b(0.7, 0.7, 0.0, 0.0, 0.2),
            Kind::Spruce => b(20.0, 3.0, 1.2, 0.36, 1.0),
            Kind::Larch => b(17.0, 2.8, 3.0, 0.32, 0.6),
            Kind::Birch => b(13.0, 2.8, 3.5, 0.2, 0.6),
            Kind::Meadow => b(0.5, 0.7, 0.0, 0.0, 0.05),
            Kind::Coconut => b(13.0, 3.0, 10.5, 0.2, 0.4),
            Kind::Banana => b(3.6, 1.9, 0.6, 0.14, 0.5),
            Kind::Hibiscus => b(2.2, 1.6, 0.2, 0.0, 0.7),
            Kind::Frangipani => b(5.0, 2.6, 1.6, 0.16, 0.5),
            Kind::Treefern => b(5.5, 2.4, 3.8, 0.15, 0.4),
            Kind::Jungle => b(1.2, 1.1, 0.0, 0.0, 0.3),
            Kind::MapleRed => b(13.0, 4.6, 3.0, 0.34, 0.8),
            Kind::MapleGold => b(13.0, 4.6, 3.0, 0.34, 0.8),
            Kind::Aspen => b(14.0, 2.6, 4.0, 0.2, 0.6),
            Kind::Sumac => b(2.4, 1.7, 0.2, 0.0, 0.6),
            Kind::Leaves => b(0.25, 1.0, 0.0, 0.0, 0.0),
            Kind::Moss => b(0.4, 0.9, 0.0, 0.0, 0.05),
            Kind::Lupin => b(0.8, 0.6, 0.0, 0.0, 0.1),
            Kind::Ohia => b(6.5, 2.6, 2.0, 0.2, 0.6),
            Kind::Scots => b(17.0, 3.8, 9.5, 0.36, 0.7),
            Kind::Bracken => b(1.1, 0.9, 0.0, 0.0, 0.15),
            Kind::Alder => b(11.0, 3.4, 2.0, 0.24, 0.8),
            Kind::Iris => b(1.1, 0.6, 0.0, 0.0, 0.15),
            Kind::WindCypress => b(15.0, 7.2, 4.0, 0.45, 0.9),
            Kind::CoastPine => b(22.0, 4.8, 9.5, 0.4, 0.8),
            Kind::CoastScrub => b(1.3, 1.5, 0.0, 0.0, 0.6),
            Kind::IcePlant => b(0.35, 1.5, 0.0, 0.0, 0.05),
            Kind::CabbagePalm => b(11.0, 2.4, 8.2, 0.2, 0.5),
            Kind::GreyPine => b(11.0, 5.4, 4.2, 0.32, 0.6),
            Kind::Eucalyptus => b(28.0, 6.0, 11.0, 0.55, 0.5),
            Kind::Creosote => b(1.5, 1.2, 0.0, 0.0, 0.3),
            Kind::Mesquite => b(6.3, 4.4, 1.3, 0.24, 0.6),
        }
    }
    pub fn is_tree(self) -> bool {
        self.build().trunk > 0.0
    }
    /// A mat that lies on the slope.
    pub fn is_mat(self) -> bool {
        self == Kind::IcePlant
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
            Kind::Gorse => "gorse",
            Kind::Marram => "marram",
            Kind::Heather => "heather",
            Kind::Thorn => "thorn",
            Kind::Beech => "beech",
            Kind::Linden => "linden",
            Kind::Willow => "willow",
            Kind::Poplar => "poplar",
            Kind::Rhododendron => "rhododendron",
            Kind::Fern => "fern",
            Kind::Saguaro => "saguaro",
            Kind::Barrel => "barrel",
            Kind::Cholla => "cholla",
            Kind::Ocotillo => "ocotillo",
            Kind::Joshua => "joshua",
            Kind::Paloverde => "paloverde",
            Kind::Sage => "sage",
            Kind::Spruce => "spruce",
            Kind::Larch => "larch",
            Kind::Birch => "birch",
            Kind::Meadow => "meadow",
            Kind::Coconut => "coconut",
            Kind::Banana => "banana",
            Kind::Hibiscus => "hibiscus",
            Kind::Frangipani => "frangipani",
            Kind::Treefern => "treefern",
            Kind::Jungle => "jungle",
            Kind::MapleRed => "maplered",
            Kind::MapleGold => "maplegold",
            Kind::Aspen => "aspen",
            Kind::Sumac => "sumac",
            Kind::Leaves => "leafpile",
            Kind::Moss => "moss",
            Kind::Lupin => "lupin",
            Kind::Ohia => "ohia",
            Kind::Scots => "scotspine",
            Kind::Bracken => "bracken",
            Kind::Alder => "alder",
            Kind::Iris => "iris",
            Kind::WindCypress => "windcypress",
            Kind::CoastPine => "coastpine",
            Kind::CoastScrub => "coastscrub",
            Kind::IcePlant => "iceplant",
            Kind::CabbagePalm => "cabbagepalm",
            Kind::GreyPine => "greypine",
            Kind::Eucalyptus => "eucalyptus",
            Kind::Creosote => "creosote",
            Kind::Mesquite => "mesquite",
        }
    }
    /// The kind that a course calls by this name, and its shape where a letter asks for one: `oak`, `oak_b`.
    pub fn named(name: &str) -> Option<(Kind, Option<u32>)> {
        let find = |n: &str| Kind::ALL.into_iter().find(|k| k.file() == n);
        find(name).map(|k| (k, None)).or_else(|| {
            let (n, letter) = name.rsplit_once('_')?;
            let shape = letter.bytes().next().filter(|b| letter.len() == 1 && (b'a'..=b'f').contains(b))?;
            Some((find(n)?, Some(u32::from(shape - b'a'))))
        })
    }
}

/// A loose group of plants inside an ellipse.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wood {
    pub mix: Vec<Kind>,
    pub at: At,
    pub size: At,
    #[serde(default)]
    pub turn: f64,
    pub n: u32,
}

/// Plants in a line.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub kind: Kind,
    pub from: At,
    pub to: At,
    pub gap: f64,
}

/// A building or prop: model name, where, turn in degrees, scale.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site(pub String, pub f64, pub f64, pub f64, pub f64);

/// The model of a site, where a course calls it by another name.
pub fn file_name(site: &str) -> &str {
    match site {
        "wall" => "drywall_4m",
        "cart" => "golf_cart",
        "sailboat_a" => "sailboat_sloop",
        "sailboat_b" => "sailboat_dinghy",
        "yacht" => "motor_yacht",
        s => s,
    }
}

pub const COURSES: &[&str] = &[include_str!("../data/porto_velara.ron")];

pub fn load(text: &str) -> Result<Course, String> {
    let mut c: Course = ron::from_str(text).map_err(|e| e.to_string())?;
    let country = Country::of(c.setting, c.shape);
    if c.scenery.is_empty() {
        c.scenery = c.setting.scenery();
    }
    for h in &mut c.holes {
        (h.country, h.scenery) = (country, c.scenery.clone());
    }
    if c.holes.is_empty()
        || c.holes.iter().any(|h| {
            let own = h.place.is_none() && (h.fairway.len() < 2 || h.rise.is_empty());
            own || h.green.pins.is_empty() || h.place.as_ref().is_some_and(|p| p.tees.is_empty())
        })
    {
        return Err(format!("{}: a hole is incomplete", c.name));
    }
    Ok(c)
}

/// A packed course. Its land is looked over too.
pub fn open(file: &[u8]) -> Result<Course, String> {
    let course = on_shelf(Source::Bytes(file.into()))?;
    course.pack.as_ref().map(Packed::land).transpose()?;
    Ok(course)
}

/// The same without a look at its land, which takes a while.
pub fn on_shelf(file: Source) -> Result<Course, String> {
    let (mut course, pack) = Packed::look(file)?;
    course.pack = Some(pack);
    Ok(course)
}

/// The practice range: one wide hole with seven greens to aim at. It is no course of the list.
pub const RANGE: &str = include_str!("../data/range.ron");

pub fn range() -> Option<Course> {
    load(RANGE).ok()
}

/// The number of the range where a course has its place in the list.
pub const RANGE_AT: usize = usize::MAX;

/// The range, read once.
#[cfg(feature = "std")]
pub fn the_range() -> &'static Course {
    static IT: std::sync::OnceLock<Course> = std::sync::OnceLock::new();
    IT.get_or_init(|| range().expect("the tests read it"))
}

/// A course by its place in the list, or the range.
#[cfg(feature = "std")]
pub fn place(i: usize) -> Option<Course> {
    if i == RANGE_AT { Some(the_range().clone()) } else { courses().into_iter().nth(i) }
}

/// All courses in the game. The text is checked by tests, so this cannot fail in a release.
#[cfg(not(feature = "std"))]
pub fn courses() -> Vec<Course> {
    COURSES.iter().filter_map(|t| load(t).ok()).collect()
}

/// The same, read once, with those that were added.
#[cfg(feature = "std")]
pub fn courses() -> Vec<Course> {
    shelf().read().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(feature = "std")]
fn shelf() -> &'static std::sync::RwLock<Vec<Course>> {
    static ALL: std::sync::OnceLock<std::sync::RwLock<Vec<Course>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Course> = COURSES.iter().filter_map(|t| load(t).ok()).collect();
        others().into_iter().for_each(|c| put(&mut all, c));
        all.into()
    })
}

/// A course takes the place of the one with the same id.
#[cfg(feature = "std")]
fn put(all: &mut Vec<Course>, c: Course) {
    match all.iter_mut().find(|a| a.id == c.id) {
        Some(a) => *a = c,
        None => all.push(c),
    }
}

/// Puts a packed course on the shelf, behind the others. Its place there tells it apart while the game runs;
/// whatever is kept goes by its id.
#[cfg(feature = "std")]
pub fn add(file: Source) -> Result<String, String> {
    let c = on_shelf(file)?;
    let id = c.id.clone();
    put(&mut shelf().write().unwrap_or_else(|e| e.into_inner()), c);
    Ok(id)
}

/// Puts a packed course first and takes away those that are only part of the program.
#[cfg(feature = "std")]
pub fn settle(first: &str) -> bool {
    let mut all = shelf().write().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|c| c.id == first && c.pack.is_some()) {
        return false;
    }
    all.retain(|c| c.pack.is_some());
    all.sort_by_key(|c| c.id != first);
    true
}

/// The courses that are part of the program, also when they are not played here.
#[cfg(feature = "std")]
pub fn own() -> &'static [Course] {
    static OWN: std::sync::OnceLock<Vec<Course>> = std::sync::OnceLock::new();
    OWN.get_or_init(|| COURSES.iter().filter_map(|t| load(t).ok()).collect())
}

/// Takes a course away again. Not while a round is played: those behind it move up.
#[cfg(feature = "std")]
pub fn remove(id: &str) {
    shelf().write().unwrap_or_else(|e| e.into_inner()).retain(|c| c.id != id);
}

/// Course files in the folder `FAIRWHIRL_COURSES`: a way to work on a course without building the game.
#[cfg(feature = "std")]
fn others() -> Vec<Course> {
    let Some(dir) = std::env::var_os("FAIRWHIRL_COURSES") else { return vec![] };
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    let read = |f: &std::path::PathBuf| match f.extension()?.to_str()? {
        "ron" => Some(load(&std::fs::read_to_string(f).ok()?)),
        "fwcourse" => Some(on_shelf(Source::File(f.as_path().into()))),
        _ => None,
    };
    files.iter().filter_map(|f| read(f)?.inspect_err(|e| std::eprintln!("{}: {e}", f.display())).ok()).collect()
}
