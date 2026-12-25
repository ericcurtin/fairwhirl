// SPDX-License-Identifier: Apache-2.0
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    /// For phones of the simplest kind.
    Lowest,
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl Tier {
    pub const ALL: [Tier; 5] = [Tier::Lowest, Tier::Low, Tier::Medium, Tier::High, Tier::Ultra];
    pub fn label(self) -> &'static str {
        match self {
            Tier::Lowest => "Lowest",
            Tier::Low => "Low",
            Tier::Medium => "Medium",
            Tier::High => "High",
            Tier::Ultra => "Ultra",
        }
    }
    pub fn named(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(s))
    }
}

/// Some graphics cards smooth edges with four samples but not with two.
pub static FOUR: AtomicBool = AtomicBool::new(false);

/// `--samples` and `--pixels`, to try things on a device. 0 for what belongs to the tier.
pub static SAMPLES: AtomicU32 = AtomicU32::new(0);
/// Hundredths of a million.
pub static PIXELS: AtomicU32 = AtomicU32::new(0);

/// What a tier turns on.
#[derive(Resource, Clone, Debug)]
pub struct Quality {
    pub tier: Tier,
    pub shadow_size: usize,
    pub cascades: usize,
    pub shadow_reach: f32,
    pub sky_small: bool,
    /// Size of each ground texture layer.
    pub layer_size: usize,
    /// Grass blades per square metre next to the camera, and how far they go.
    pub grass: f32,
    pub grass_reach: f32,
    pub ao: bool,
    pub bloom: bool,
    /// Share of the screen size for water reflections, 0 for none.
    pub mirror: f32,
    pub msaa: u32,
    /// Millions of pixels drawn in 3D. Bigger screens are stretched to fit, the interface is not.
    pub pixels: f32,
    /// Distance scale for detailed trees.
    pub trees: f32,
    /// Metres from the camera where pictures replace tree models.
    pub models: f32,
    pub crowd: f32,
    /// Texture samples along a surface seen at a low angle.
    pub aniso: u16,
    /// Soft shadow edges.
    pub soft: bool,
}

impl Quality {
    pub fn new(tier: Tier) -> Self {
        let mut q = Self::of(tier);
        let (samples, pixels) = (SAMPLES.load(Ordering::Relaxed), PIXELS.load(Ordering::Relaxed));
        if samples > 0 {
            q.msaa = samples;
        }
        if pixels > 0 {
            q.pixels = pixels as f32 / 100.0;
        }
        if q.msaa == 2 && FOUR.load(Ordering::Relaxed) {
            q.msaa = 4;
        }
        q
    }
    fn of(tier: Tier) -> Self {
        match tier {
            Tier::Lowest => Self {
                tier,
                shadow_size: 1024,
                cascades: 1,
                shadow_reach: 34.0,
                sky_small: true,
                layer_size: 512,
                grass: 34.0,
                grass_reach: 7.0,
                ao: false,
                bloom: false,
                mirror: 0.0,
                msaa: 2,
                pixels: 0.5,
                trees: 0.3,
                models: 34.0,
                crowd: 0.2,
                aniso: 1,
                soft: false,
            },
            Tier::Low => Self {
                tier,
                shadow_size: 1024,
                cascades: 2,
                shadow_reach: 60.0,
                sky_small: true,
                layer_size: 512,
                grass: 60.0,
                grass_reach: 12.0,
                ao: false,
                bloom: false,
                mirror: 0.0,
                msaa: 2,
                pixels: 0.95,
                trees: 0.45,
                models: 55.0,
                crowd: 0.4,
                aniso: 2,
                soft: false,
            },
            Tier::Medium => Self {
                tier,
                shadow_size: 2048,
                cascades: 3,
                shadow_reach: 120.0,
                sky_small: false,
                layer_size: 1024,
                grass: 130.0,
                grass_reach: 20.0,
                ao: false,
                bloom: true,
                mirror: 0.0,
                msaa: 2,
                pixels: 1.3,
                trees: 0.8,
                models: 95.0,
                crowd: 0.8,
                aniso: 4,
                soft: false,
            },
            Tier::High => Self {
                tier,
                shadow_size: 3072,
                cascades: 4,
                shadow_reach: 190.0,
                sky_small: false,
                layer_size: 1024,
                grass: 220.0,
                grass_reach: 30.0,
                ao: false,
                bloom: true,
                mirror: 0.5,
                msaa: 4,
                pixels: 4.2,
                trees: 1.0,
                models: 170.0,
                crowd: 1.0,
                aniso: 8,
                soft: true,
            },
            Tier::Ultra => Self {
                tier,
                shadow_size: 4096,
                cascades: 4,
                shadow_reach: 240.0,
                sky_small: false,
                layer_size: 1024,
                grass: 320.0,
                grass_reach: 42.0,
                ao: true,
                bloom: true,
                mirror: 0.75,
                msaa: 1,
                pixels: 9.0,
                trees: 1.6,
                models: 320.0,
                crowd: 1.0,
                aniso: 16,
                soft: true,
            },
        }
    }
    /// Size of the 3D picture for a screen of this size.
    pub fn picture(&self, screen: UVec2) -> UVec2 {
        let k = (self.pixels * 1e6 / screen.element_product().max(1) as f32).sqrt();
        if k > 0.94 { screen.max(UVec2::splat(64)) } else { (screen.as_vec2() * k).round().as_uvec2().max(UVec2::splat(64)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_screens_are_stretched_on_low_only() {
        let hd = UVec2::new(1920, 1080);
        assert!(Quality::new(Tier::Low).picture(hd).x < 1400);
        assert_eq!(Quality::new(Tier::High).picture(hd), hd);
        assert!(Quality::new(Tier::Low).picture(UVec2::ZERO).x >= 64);
    }
}
