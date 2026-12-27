// SPDX-License-Identifier: Apache-2.0
use crate::Launch;
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Surface {
    Tee,
    Fairway,
    FirstCut,
    #[default]
    Rough,
    DeepRough,
    Sand,
    Green,
    Fringe,
    Water,
    Path,
    Rock,
    Beach,
    /// Firm sand or pine needles past the rough.
    Waste,
}

/// How a surface treats the ball.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// Scales the bounce.
    pub bounce: f64,
    /// Sliding friction.
    pub grip: f64,
    /// Rolling resistance as a fraction of gravity.
    pub roll: f64,
    /// How far the turf gives under a landing ball, 0 to 1.
    pub soft: f64,
    /// Share of ball speed kept when playing from here.
    pub speed: f64,
    /// Share of spin kept when playing from here.
    pub spin: f64,
    /// Extra spread when playing from here, degrees.
    pub spread: f64,
}

impl Surface {
    pub const ALL: [Surface; 13] = [
        Surface::Tee,
        Surface::Fairway,
        Surface::FirstCut,
        Surface::Rough,
        Surface::DeepRough,
        Surface::Sand,
        Surface::Green,
        Surface::Fringe,
        Surface::Water,
        Surface::Path,
        Surface::Rock,
        Surface::Beach,
        Surface::Waste,
    ];

    pub fn feel(self) -> Feel {
        let f = |bounce, grip, roll, soft, speed, spin, spread| Feel { bounce, grip, roll, soft, speed, spin, spread };
        match self {
            Surface::Tee => f(1.0, 0.40, 0.11, 0.9, 1.0, 1.0, 0.0),
            Surface::Fairway => f(1.0, 0.40, 0.12, 0.9, 1.0, 1.0, 0.0),
            Surface::FirstCut => f(0.85, 0.42, 0.20, 0.9, 0.97, 0.9, 0.3),
            Surface::Rough => f(0.60, 0.45, 0.42, 1.0, 0.90, 0.65, 0.9),
            Surface::DeepRough => f(0.35, 0.50, 0.85, 1.0, 0.76, 0.45, 1.8),
            Surface::Sand => f(0.15, 0.60, 1.10, 1.0, 0.80, 0.80, 1.2),
            Surface::Beach => f(0.20, 0.55, 0.80, 1.0, 0.84, 0.80, 1.0),
            Surface::Waste => f(0.75, 0.45, 0.30, 0.7, 0.90, 0.75, 0.9),
            // Rolls out about 3.2 m on the stimpmeter.
            Surface::Green => f(0.92, 0.42, 0.0535, 1.22, 1.0, 1.0, 0.0),
            Surface::Fringe => f(0.95, 0.40, 0.085, 1.0, 1.0, 1.0, 0.0),
            Surface::Water => f(0.0, 1.0, 5.0, 1.0, 0.0, 0.0, 0.0),
            Surface::Path => f(1.55, 0.30, 0.05, 0.0, 0.94, 0.9, 0.5),
            Surface::Rock => f(1.60, 0.35, 0.15, 0.0, 0.85, 0.7, 1.5),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Surface::Tee => "Tee",
            Surface::Fairway => "Fairway",
            Surface::FirstCut => "First cut",
            Surface::Rough => "Rough",
            Surface::DeepRough => "Deep rough",
            Surface::Sand => "Bunker",
            Surface::Green => "Green",
            Surface::Fringe => "Fringe",
            Surface::Water => "Water",
            Surface::Path => "Path",
            Surface::Rock => "Rocks",
            Surface::Beach => "Beach",
            Surface::Waste => "Waste ground",
        }
    }
}

/// How much a bad lie costs a shot that was measured on a mat. Always the same share, never luck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lies {
    #[default]
    Realistic,
    Light,
    Off,
}

impl Lies {
    pub const ALL: [Lies; 3] = [Lies::Realistic, Lies::Light, Lies::Off];

    /// Shares of ball speed and spin that are left.
    pub fn keeps(self, lie: Surface) -> (f64, f64) {
        let f = lie.feel();
        let k = match self {
            Lies::Realistic => 1.0,
            Lies::Light => 0.5,
            Lies::Off => 0.0,
        };
        (1.0 - (1.0 - f.speed) * k, 1.0 - (1.0 - f.spin) * k)
    }
    pub fn play(self, l: Launch, lie: Surface) -> Launch {
        let (speed, spin) = self.keeps(lie);
        Launch { speed: l.speed * speed, spin: l.spin * spin, ..l }
    }
    pub fn label(self) -> &'static str {
        match self {
            Lies::Realistic => "Realistic",
            Lies::Light => "Light",
            Lies::Off => "Off",
        }
    }
}

/// Something round that stands on the ground: a trunk, a pole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub centre: DVec2,
    pub radius: f64,
    pub top: f64,
}

/// A side of something solid, where a ball meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// Bottom of the ball when it touches.
    pub at: DVec3,
    pub normal: DVec3,
    /// On top of something: the way down.
    pub off: DVec2,
}

/// The land as the ball sees it. World space, metres, y up.
pub trait Ground {
    fn height(&self, x: f64, z: f64) -> f64;
    fn surface(&self, x: f64, z: f64) -> Surface;
    /// Water surface height where there is water.
    fn water(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn out_of_bounds(&self, _x: f64, _z: f64) -> bool {
        false
    }
    /// Leaf density at a point, 0 for clear air.
    fn leaves(&self, _p: DVec3) -> f64 {
        0.0
    }
    /// Whether a bush grows here, too thick to stand in.
    fn thicket(&self, _p: DVec3) -> bool {
        false
    }
    fn post(&self, _p: DVec3) -> Option<Post> {
        None
    }
    /// The first wall or roof between two points.
    fn wall(&self, _from: DVec3, _to: DVec3) -> Option<Wall> {
        None
    }
    fn normal(&self, x: f64, z: f64) -> DVec3 {
        const E: f64 = 0.25;
        let dx = self.height(x + E, z) - self.height(x - E, z);
        let dz = self.height(x, z + E) - self.height(x, z - E);
        DVec3::new(-dx, 2.0 * E, -dz).normalize()
    }
}

/// An endless flat field, for the range, tests and yardages.
#[derive(Clone, Copy, Debug)]
pub struct Flat(pub Surface);

impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn surface(&self, _: f64, _: f64) -> Surface {
        self.0
    }
    fn normal(&self, _: f64, _: f64) -> DVec3 {
        DVec3::Y
    }
}
