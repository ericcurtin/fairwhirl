// SPDX-License-Identifier: Apache-2.0
//! Parts of buildings that move. The name of the node in the model says how:
//! `spin_x`, `spin_z` turn about their own axis, `ride` goes to and fro along
//! the rope, `fall` is a sheet of falling water and `steam` a set of puffs.

use bevy::{
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};
use std::f32::consts::TAU;

pub type FlowMaterial = ExtendedMaterial<StandardMaterial, FlowExt>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct FlowExt {
    /// 0 water or 1 steam, speed, streaks per metre, strength.
    #[uniform(100)]
    pub look: Vec4,
}

impl MaterialExtension for FlowExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/flow.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Axis and turns per second.
    Turn(Vec3, f32),
    /// Metres to each side and metres per second.
    Ride(f32, f32),
    Fall,
    Steam,
}

/// Where a moving part sits when it is at rest.
#[derive(Component)]
pub struct Rest(Transform);

impl Motion {
    /// From the building and the name of the part.
    pub fn of(site: &str, part: &str) -> Option<Self> {
        let turns = match site.trim_end_matches("_lod1") {
            "windmill" => 0.11,
            "mill" => 0.09,
            "windpump" => 0.45,
            "paddle_steamer" => 0.30,
            _ => 0.15,
        };
        Some(match part.split('.').next()? {
            "spin_x" => Motion::Turn(Vec3::X, turns),
            "spin_z" => Motion::Turn(Vec3::Z, turns),
            "ride" => Motion::Ride(26.0, 2.2),
            "fall" => Motion::Fall,
            "steam" => Motion::Steam,
            _ => return None,
        })
    }

    fn at(self, rest: &Transform, t: f32) -> Transform {
        match self {
            Motion::Turn(axis, turns) => {
                let turn = Quat::from_axis_angle(axis, (t * turns).fract() * TAU);
                rest.with_rotation(rest.rotation * turn)
            }
            // Slows down before it turns back.
            Motion::Ride(far, speed) => {
                rest.with_translation(rest.translation + rest.rotation * Vec3::X * far * (t * speed / far).sin())
            }
            Motion::Fall | Motion::Steam => *rest,
        }
    }
}

/// The two materials without pictures.
pub struct Flows {
    fall: Handle<FlowMaterial>,
    steam: Handle<FlowMaterial>,
}

impl Flows {
    pub fn new(all: &mut Assets<FlowMaterial>) -> Self {
        let mut make = |rough, look| {
            let base = StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                perceptual_roughness: rough,
                diffuse_transmission: 0.4,
                ..default()
            };
            all.add(ExtendedMaterial { base, extension: FlowExt { look } })
        };
        Self { fall: make(0.25, Vec4::new(0.0, 4.6, 1.0, 1.0)), steam: make(1.0, Vec4::new(1.0, 0.32, 1.0, 0.55)) }
    }
}

/// Sets one part of a building in motion.
pub fn stir(part: &mut EntityCommands, motion: Motion, rest: Transform, flows: &Flows) {
    let flow = match motion {
        Motion::Fall => &flows.fall,
        Motion::Steam => &flows.steam,
        _ => {
            part.insert((motion, Rest(rest)));
            return;
        }
    };
    part.remove::<MeshMaterial3d<StandardMaterial>>().insert((MeshMaterial3d(flow.clone()), NotShadowCaster));
}

pub fn turn(time: Res<Time>, mut parts: Query<(&Motion, &Rest, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (m, rest, mut at) in &mut parts {
        *at = m.at(&rest.0, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_move_by_their_names() {
        assert_eq!(Motion::of("windmill", "spin_z.001"), Some(Motion::Turn(Vec3::Z, 0.11)));
        assert_eq!(Motion::of("windmill_lod1", "spin_z"), Motion::of("windmill", "spin_z"));
        assert_eq!(Motion::of("fountain", "fall"), Some(Motion::Fall));
        assert_eq!(Motion::of("church", "spinster"), None);
        let rest = Transform::from_xyz(3.0, 9.0, 1.0);
        let half = Motion::Turn(Vec3::Z, 0.5).at(&rest, 1.0);
        assert_eq!(half.translation, rest.translation);
        assert!((half.rotation * Vec3::X + Vec3::X).length() < 1e-5);
        assert!((0..200).all(|t| (Motion::Ride(26.0, 2.2).at(&rest, t as f32).translation.x - 3.0).abs() <= 26.0));
    }
}
