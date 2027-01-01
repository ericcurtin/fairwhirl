// SPDX-License-Identifier: Apache-2.0
//! How everybody sits for a portrait.

use super::{moves::*, rig::Pose};
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;

/// Degrees the body is turned from the camera, the head leans to the side, and lifts the chin.
pub struct Sitter {
    pub turn: f32,
    pub tilt: f32,
    pub chin: f32,
    face: [f32; 11],
}

/// By the name of the model, whatever is worn.
fn sitter(id: &str) -> Option<Sitter> {
    let mut who = id;
    while let Some(less) = ["_b", "_c", "_v2", "_v3", "_v4", "_v5"].iter().find_map(|s| who.strip_suffix(s)) {
        who = less;
    }
    let (turn, tilt, chin, list): (f32, f32, f32, &[(usize, f32)]) = match who {
        "juno" => (24.0, 5.0, 1.0, &[(SMILE, 0.75), (BROWS, 0.35)]),
        "crappy" => (-20.0, -4.0, 5.0, &[(SMIRK, 0.9), (SMILE, 0.6), (BROWS, 0.3)]),
        "saige" => (22.0, 1.5, 1.0, &[(SMILE, 0.95), (SMIRK, 0.2), (BROWS, 0.2)]),
        "odalys" => (-24.0, 2.0, 3.0, &[(SMIRK, 0.5), (SMILE, 0.35)]),
        "pim" => (22.0, -6.0, -4.0, &[(SMILE, 0.55), (BROWS, 0.6), (SAD, 0.15)]),
        "xiulan" => (-22.0, 3.0, 0.0, &[(SMILE, 0.75)]),
        "baz" => (18.0, -3.0, 2.0, &[(SMILE, 0.9), (LAUGH, 0.35)]),
        "marisol" => (-28.0, 3.0, 5.0, &[(SMILE, 0.7), (SMIRK, 0.4), (ANGRY, 0.15)]),
        "ignatius" => (30.0, 4.0, 3.0, &[(SMIRK, 0.7), (SMILE, 0.4), (BROWS, 0.7)]),
        "desmond" => (-24.0, 4.0, 5.0, &[(SMILE, 0.75), (BROWS, 0.5)]),
        "inga" => (20.0, -4.0, -2.0, &[(SMILE, 0.6), (BROWS, 0.3)]),
        "bruno" => (-22.0, 3.0, 0.0, &[(SMILE, 0.9), (BROWS, 0.2)]),
        "moss" => (20.0, -5.0, -1.0, &[(SMILE, 0.45), (BROWS, 0.5)]),
        "guest_gran" => (-20.0, 5.0, 0.0, &[(SMILE, 1.0)]),
        "guest_lapp" => (24.0, 2.0, 2.0, &[(SMIRK, 0.6), (FROWN, 0.25)]),
        "guest_vane" => (-28.0, 0.0, 6.0, &[(SMIRK, 0.7), (BROWS, 0.35)]),
        "guest_duffy" => (20.0, -4.0, 1.0, &[(SMILE, 0.9), (LAUGH, 0.3)]),
        "guest_pomfret" => (-16.0, 0.0, 5.0, &[(FROWN, 0.5), (BROWS, 0.25)]),
        "fan_11" => (24.0, 5.0, 1.0, &[(SMILE, 0.9), (BROWS, 0.2)]),
        _ if who.starts_with("fan") => (-20.0, 3.0, 0.0, &[(SMILE, 0.7)]),
        _ => return None,
    };
    Some(Sitter { turn, tilt, chin, face: face(list) })
}

/// Way the body faces.
pub fn turned(id: &str) -> Quat {
    Quat::from_rotation_y(sitter(id).map_or(0.0, |s| s.turn).to_radians())
}

/// Stands still and looks at the camera, which is towards +Z.
pub fn sit(id: &str, style: SwingStyle, stands: Quat) -> Pose {
    let mut p = wait(SwingStyle::Smooth, 0.0);
    let s = sitter(id).unwrap_or(Sitter { turn: 0.0, tilt: 0.0, chin: 0.0, face: portrait(style) });
    p.face = s.face;
    p.tilt = s.tilt;
    p.look = stands.inverse() * Vec3::new(0.03, s.chin.to_radians().sin() - 0.01, 1.0);
    p
}
