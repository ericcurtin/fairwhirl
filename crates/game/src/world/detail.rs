// SPDX-License-Identifier: Apache-2.0
//! Which of its shapes a thing shows. The bundle for phones has plainer ones of buildings, boats and
//! small things, each with how far its surface is off. One is shown as soon as that is less than a
//! third of a dot, so nobody can see the difference, also when the camera looks at it more closely.

use super::trial::Trial;
use crate::camera::Eye;
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// A shape off by `off.0` metres, shown until one that is off by `off.1` is good enough.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub off: [f32; 2],
    /// From its middle to its edge in metres.
    pub wide: f32,
}

/// The part of a dot that nobody sees.
const HAIR: f32 = 0.3;

/// Everything in its finest shape and nobody left out, for a comparison.
pub static FINEST: AtomicBool = AtomicBool::new(false);

/// How far things so many metres away may be off. `half` is the tangent of half the angle that the picture
/// is high, `dots` its height in dots.
fn allowed(away: f32, half: f32, dots: f32) -> f32 {
    away.max(0.0) * half * 2.0 / dots * HAIR
}

type Seen<'a> = (&'a Shape, &'a GlobalTransform, &'a mut Visibility);

pub fn choose(eye: Query<(&Camera, &GlobalTransform, &Projection), With<Eye>>, mut all: Query<Seen, Without<Trial>>) {
    let Ok((camera, eye, lens)) = eye.single() else { return };
    let Some(lens) = crate::camera::lens(lens) else { return };
    let Some(size) = camera.physical_target_size() else { return };
    let (at, half, dots) = (eye.translation(), (lens.fov * 0.5).tan(), size.y.max(1) as f32);
    let finest = FINEST.load(Ordering::Relaxed);
    for (s, t, mut v) in &mut all {
        let scale = t.scale().max_element();
        let may = allowed(t.translation().distance(at) - s.wide * scale, half, dots) / scale.max(1e-6);
        let may = if finest { 0.0 } else { may.max(0.0) };
        let shown = s.off[0] <= may && may < s.off[1];
        v.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the Redmi 13 a dot of the world is about a millimetre wide for every metre it is away.
    #[test]
    fn plainer_shapes_come_where_no_dot_shows_them() {
        let half = (0.70f32 * 0.5).tan();
        let from = |off: f32| (1..4000).map(|m| m as f32 * 0.25).find(|m| allowed(*m, half, 694.0) >= off).unwrap();
        assert!((8.0..12.0).contains(&from(0.003)), "{}", from(0.003));
        assert!((230.0..280.0).contains(&from(0.08)), "{}", from(0.08));
        // Twice as near through the lens is as good as twice as near.
        assert!((allowed(100.0, half, 694.0) / allowed(50.0, half * 2.0, 694.0) - 1.0).abs() < 1e-5);
    }
}
