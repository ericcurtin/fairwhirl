// SPDX-License-Identifier: Apache-2.0
//! Colours and ground pictures of a course: those of its setting, then its own.

use super::land::LAYERS;
use bevy::prelude::*;
use fairwhirl_content::{
    Course,
    course::{CoverKind, Mowing, Setting, Tint},
};

/// Everything about the look of a course, nothing left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub mowing: Mowing,
    pub fairway: Vec3,
    pub rough: Vec3,
    /// Height of the grass blades in the rough, 1 is usual.
    pub tall: f32,
    pub sand: Vec3,
    pub rock: Vec3,
    /// How strongly the rock is layered.
    pub bands: f32,
    pub path: Vec3,
    /// Walls of stacked turf, 0 to 1.
    pub turf: f32,
    pub cover: Vec3,
    /// Metres from the fairway where the cover begins and where it is complete, how much of it, how patchy.
    pub reach: Vec4,
    /// Shallow and deep, linear light.
    pub sea: (Vec3, Vec3),
    pub pond: (Vec3, Vec3),
    pub murk: f32,
    pub haze: Vec3,
    pub far: f32,
    /// Snow lies above this height.
    pub snow: f32,
    /// Ground pictures, in the order of [`LAYERS`].
    pub ground: Vec<String>,
}

const NO_SNOW: f32 = 1e5;

impl Palette {
    pub fn new(c: &Course) -> Self {
        let v = |t: Tint| Vec3::new(t.0, t.1, t.2);
        let mut p = Self::of(c.setting);
        let l = &c.look;
        let set = |to: &mut Vec3, t: Option<Tint>| *to = t.map_or(*to, v);
        set(&mut p.fairway, l.fairway);
        set(&mut p.rough, l.rough);
        set(&mut p.sand, l.sand);
        set(&mut p.rock, l.rock);
        set(&mut p.cover, l.cover);
        set(&mut p.path, l.path);
        p.bands = l.bands.unwrap_or(p.bands);
        p.turf = l.turf.unwrap_or(p.turf);
        p.mowing = l.mowing.unwrap_or(p.mowing);
        p.sea = l.sea.map_or(p.sea, |s| (v(s.0), v(s.1)));
        p.pond = l.pond.map_or(p.pond, |s| (v(s.0), v(s.1)));
        p.murk = l.murk.unwrap_or(p.murk);
        (p.haze, p.far) = l.haze.map_or((p.haze, p.far), |h| (v(h.0), h.1));
        p.snow = l.snow.unwrap_or(p.snow);
        // Bare country ends sharply, grass and heather fade in.
        let cover = c.holes.first().map(|h| h.country.cover).unwrap_or_default();
        let from = cover.from as f32;
        let (soft, much, patchy) = match cover.kind {
            CoverKind::Grass => (20.0, p.reach.z, 1.0),
            CoverKind::Sand => (1.6, 1.0, 0.0),
            CoverKind::Lava => (1.0, 1.0, 0.0),
            CoverKind::Leaves => (12.0, 0.9, 0.55),
            CoverKind::Heather => (4.0, 0.95, 0.25),
            CoverKind::Moss => (3.0, 1.0, 0.1),
            CoverKind::Needles => (3.0, 0.95, 0.2),
        };
        p.reach = Vec4::new(from, from + soft, much, patchy);
        let floor = match cover.kind {
            CoverKind::Grass => None,
            CoverKind::Sand => Some("desert"),
            CoverKind::Lava => Some("lava"),
            CoverKind::Leaves => Some("leaves"),
            CoverKind::Heather => Some("heather"),
            CoverKind::Moss => Some("moss"),
            CoverKind::Needles => Some("needles"),
        };
        if let Some(f) = floor {
            p.put("scrub", f);
        }
        for (layer, file) in &l.ground {
            p.put(layer, file);
        }
        p
    }

    fn put(&mut self, layer: &str, file: &str) {
        match LAYERS.iter().position(|l| *l == layer) {
            Some(i) => self.ground[i] = file.into(),
            None => error!("no ground layer {layer}"),
        }
    }

    fn of(s: Setting) -> Self {
        let mut p = Self {
            mowing: Mowing::Bands,
            fairway: Vec3::ONE,
            rough: Vec3::ONE,
            tall: 1.0,
            sand: Vec3::ONE,
            rock: Vec3::ONE,
            bands: 1.0,
            path: Vec3::ONE,
            turf: 0.0,
            cover: Vec3::ONE,
            reach: Vec4::new(14.0, 34.0, 0.45, 1.0),
            sea: (Vec3::new(0.03, 0.60, 0.62), Vec3::new(0.004, 0.13, 0.36)),
            pond: (Vec3::new(0.10, 0.36, 0.26), Vec3::new(0.02, 0.11, 0.09)),
            murk: 1.0,
            haze: Vec3::ONE,
            far: 1.0,
            snow: NO_SNOW,
            ground: LAYERS.iter().map(|l| l.to_string()).collect(),
        };
        let v = Vec3::new;
        match s {
            Setting::Coast => p.reach.z = 0.55,
            Setting::Links => {
                p.mowing = Mowing::Plain;
                p.fairway = v(1.12, 0.98, 0.95);
                p.rough = v(1.65, 1.22, 1.05);
                p.tall = 2.1;
                p.reach = Vec4::new(6.0, 26.0, 0.8, 0.7);
                p.sea = (v(0.05, 0.36, 0.42), v(0.008, 0.075, 0.17));
                p.pond = (v(0.12, 0.27, 0.27), v(0.02, 0.07, 0.09));
                p.put("scrub", "links");
            }
            Setting::Parkland => {
                p.mowing = Mowing::Cross;
                p.fairway = v(0.90, 1.04, 0.92);
                p.rough = v(0.88, 1.04, 0.90);
                p.reach.z = 0.12;
            }
            Setting::Desert => {
                p.fairway = v(0.94, 1.04, 0.92);
                p.rough = v(1.05, 1.03, 0.95);
                p.bands = 1.6;
                p.pond = (v(0.05, 0.46, 0.44), v(0.01, 0.15, 0.20));
                p.haze = v(1.18, 1.0, 0.86);
                p.put("rock", "rock_red");
                p.put("sand", "sand_red");
                p.put("path", "desert");
            }
            Setting::Alpine => {
                p.fairway = v(0.92, 1.05, 0.90);
                p.rough = v(0.95, 1.08, 0.90);
                p.tall = 1.25;
                p.reach.z = 0.15;
                p.bands = 0.35;
                p.pond = (v(0.16, 0.56, 0.52), v(0.04, 0.27, 0.32));
                p.far = 1.3;
                p.snow = 420.0;
                p.put("rock", "rock_grey");
            }
            Setting::Island => {
                p.fairway = v(0.88, 1.08, 0.90);
                p.rough = v(0.80, 1.06, 0.85);
                p.sea = (v(0.05, 0.74, 0.68), v(0.0, 0.20, 0.42));
                p.reach.z = 0.65;
                p.put("scrub", "jungle");
                p.put("rock", "rock_black");
                p.put("sand", "sand_white");
                p.put("beach", "sand_white");
            }
            Setting::Autumn => {
                p.fairway = v(1.02, 1.0, 0.92);
                p.rough = v(1.22, 1.0, 0.92);
                p.pond = (v(0.12, 0.22, 0.20), v(0.02, 0.06, 0.07));
                p.haze = v(1.08, 1.0, 0.90);
                p.put("rock", "rock_grey");
            }
            Setting::Lava => {
                p.fairway = v(0.92, 1.05, 0.90);
                p.rough = v(1.0, 1.05, 0.85);
                p.bands = 0.2;
                p.sea = (v(0.04, 0.40, 0.46), v(0.004, 0.08, 0.20));
                p.put("rock", "rock_black");
                p.put("sand", "sand_black");
                p.put("beach", "sand_black");
                p.put("beach_wet", "sand_black");
                p.put("path", "lava");
            }
            Setting::Heath => {
                p.mowing = Mowing::Halves;
                p.fairway = v(1.06, 0.98, 0.92);
                p.rough = v(1.35, 1.12, 0.95);
                p.tall = 1.4;
                p.pond = (v(0.12, 0.13, 0.09), v(0.018, 0.022, 0.022));
                p.put("path", "desert");
            }
            Setting::Lakes => {
                p.fairway = v(0.92, 1.02, 0.96);
                p.rough = v(0.92, 1.04, 0.94);
                p.reach.z = 0.12;
                p.pond = (v(0.06, 0.30, 0.34), v(0.012, 0.10, 0.17));
            }
        }
        p
    }

    pub fn stripes(&self) -> f32 {
        match self.mowing {
            Mowing::Bands => 0.0,
            Mowing::Cross => 1.0,
            Mowing::Halves => 2.0,
            Mowing::Plain => 3.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_course_names_ground_that_exists() {
        let list = include_str!("../../../../assets.toml");
        for c in fairwhirl_content::courses() {
            let p = Palette::new(&c);
            assert!(p.reach.x < p.reach.y);
            for (layer, file) in LAYERS.iter().zip(&p.ground) {
                assert!(list.contains(&format!("path = \"ground/{file}_c.jpg\"")), "{}: {layer} is {file}", c.name);
            }
        }
    }
}
