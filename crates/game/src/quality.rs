// SPDX-License-Identifier: Apache-2.0
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl Tier {
    pub const ALL: [Tier; 4] = [Tier::Low, Tier::Medium, Tier::High, Tier::Ultra];
    pub fn label(self) -> &'static str {
        match self {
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
    /// Distance scale for detailed trees.
    pub trees: f32,
    pub crowd: f32,
    /// Share of full resolution.
    pub scale: f32,
}

impl Quality {
    pub fn new(tier: Tier) -> Self {
        match tier {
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
                trees: 0.45,
                crowd: 0.4,
                scale: 0.8,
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
                msaa: 4,
                trees: 0.8,
                crowd: 0.8,
                scale: 1.0,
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
                trees: 1.0,
                crowd: 1.0,
                scale: 1.0,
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
                trees: 1.6,
                crowd: 1.0,
                scale: 1.0,
            },
        }
    }
}
