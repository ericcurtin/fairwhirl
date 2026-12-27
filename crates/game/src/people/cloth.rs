// SPDX-License-Identifier: Apache-2.0
//! The hem of a skirt or a loose shirt: a ring of weights on springs.

use super::rig::Hem;
use bevy::prelude::*;

/// Pull towards the body, and how fast a swing dies down.
const PULL: f32 = 105.0;
const DRAG: f32 = 5.5;
/// Metres a hem may leave its place, and how little it may go into the body.
const FREE: f32 = 0.085;
const INTO: f32 = 0.003;
/// A skirt swings away from the body, but hardly round it: there the cloth between two weights would go through a leg.
const ROUND: f32 = 0.010;
const STEP: f32 = 1.0 / 120.0;

/// Where each weight is in the world, and how fast it goes.
#[derive(Clone, Debug, Default)]
pub struct Cloth(Vec<(Vec3, Vec3)>);

impl Cloth {
    /// How far each part of the hem hangs from where the body holds it, for the person's own axes.
    pub fn hang(&mut self, hem: &[Hem], place: Transform, wind: Vec3, t: f32, dt: f32) -> Vec<Vec3> {
        if self.0.len() != hem.len() {
            self.0 = hem.iter().map(|h| (place.transform_point(h.tip), Vec3::ZERO)).collect();
        }
        let steps = (dt / STEP).ceil().max(1.0);
        let dt = dt / steps;
        let back = place.rotation.inverse();
        let by: Vec<Vec3> = hem
            .iter()
            .zip(&mut self.0)
            .enumerate()
            .map(|(i, (h, (p, v)))| {
                let to = place.transform_point(h.tip);
                // The picture cut to another place.
                if p.distance(to) > 0.6 {
                    (*p, *v) = (to, Vec3::ZERO);
                }
                let gust = wind * (0.35 + 0.35 * (t * 4.3 + i as f32 * 1.9).sin() + 0.2 * (t * 1.3 + i as f32 * 0.8).sin());
                for _ in 0..steps as u32 {
                    *v += ((to - *p) * PULL + gust - *v * DRAG) * dt;
                    *p += *v * dt;
                }
                let mut off = back * (*p - to);
                off += h.out * (-INTO - off.dot(h.out)).max(0.0);
                let side = h.out.cross(h.tip - h.top).normalize_or_zero();
                let round = off.dot(side);
                if h.skirt {
                    off += side * (round.clamp(-ROUND, ROUND) - round);
                }
                off = off.clamp_length_max(FREE);
                *p = to + place.rotation * off;
                off
            })
            .collect();
        // Neighbours hold on to each other.
        let n = by.len();
        (0..n).map(|i| by[i] * 0.6 + (by[(i + 1) % n] + by[(i + n - 1) % n]) * 0.2).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> Vec<Hem> {
        let at = |i: usize| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::Z;
        (0..8).map(|i| Hem::new(at(i) * 0.15 + Vec3::Y, at(i) * 0.18 + Vec3::Y * 0.83, at(i))).collect()
    }

    #[test]
    fn a_hem_swings_out_and_settles() {
        let (mut c, hem) = (Cloth::default(), ring());
        let still = |c: &mut Cloth, x: f32| c.hang(&hem, Transform::from_xyz(x, 0.0, 0.0), Vec3::ZERO, 0.0, 1.0 / 60.0);
        still(&mut c, 0.0);
        let far = still(&mut c, 0.08).iter().map(|v| v.length()).fold(0.0, f32::max);
        assert!(far > 0.03, "moves with the body: {far}");
        for (i, v) in still(&mut c, 0.0).iter().enumerate() {
            assert!(v.dot(hem[i].out) > -0.03 && v.length() <= FREE + 1e-4);
        }
        for _ in 0..240 {
            still(&mut c, 0.0);
        }
        assert!(still(&mut c, 0.0).iter().all(|v| v.length() < 0.002));
    }

    #[test]
    fn slow_frames_stay_calm() {
        let (mut c, hem) = (Cloth::default(), ring());
        for i in 0..60 {
            let x = if i % 2 == 0 { 0.0 } else { 0.3 };
            let by = c.hang(&hem, Transform::from_xyz(x, 0.0, 0.0), Vec3::X * 9.0, i as f32, 0.1);
            assert!(by.iter().all(|v| v.is_finite() && v.length() <= FREE + 1e-4));
        }
    }
}
