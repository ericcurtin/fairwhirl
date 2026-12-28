// SPDX-License-Identifier: Apache-2.0
//! What moves by itself: boats, balloons and gulls.

use super::sites::Yard;
use bevy::prelude::*;
use fairwhirl_content::HoleMap;
use fairwhirl_core::{Ground, Rng, Surface};
use glam::DVec2;
use std::f32::consts::{PI, TAU};

/// A boat at anchor or on a slow round, or a balloon in the air.
#[derive(Component)]
pub struct Afloat {
    home: Transform,
    /// Middle and size of the round it sails.
    round: Option<(Vec3, f32)>,
    speed: f32,
    phase: f32,
    sky: bool,
    /// How much it leans in the swell.
    rolls: f32,
}

impl Afloat {
    pub fn floats(&self) -> bool {
        !self.sky
    }
}

#[derive(Component)]
pub struct Gull {
    centre: Vec3,
    reach: f32,
    speed: f32,
    phase: f32,
}

#[derive(Component)]
pub struct Wing(f32, Transform);

/// How a set piece moves, if it does.
pub fn afloat(name: &str, mut home: Transform, map: &HoleMap) -> Option<Afloat> {
    if name == "fishing_boat" {
        // Deep enough that the water covers the red of its bottom.
        home.translation.y -= 0.26 * home.scale.y;
    }
    // Size of the round, speed, and the room it keeps to the land.
    let (sails, speed, room) = match name {
        "sailboat_a" => (30.0, 1.9, 14.0),
        "sailboat_b" => (18.0, 1.3, 14.0),
        "yacht" => (46.0, 2.6, 14.0),
        "paddle_steamer" => (58.0, 2.2, 20.0),
        "swan_a" => (7.0, 0.45, 2.0),
        "fishing_boat" | "balloon" | "rowing_boat" | "canoe" => (0.0, 0.0, 0.0),
        _ => return None,
    };
    let at = home.translation;
    let wet = |p: Vec3| map.surface(p.x as f64, p.z as f64) == Surface::Water;
    // It leaves to the front, so the middle of its round is beside it. Boats near the land stay put.
    let side = home.rotation * Vec3::X;
    let clear = |c: &Vec3| (0..16).all(|i| wet(*c + Quat::from_rotation_y(i as f32 * TAU / 16.0) * Vec3::X * (sails + room)));
    let round = (sails > 0.0).then(|| [1.0, -1.0].map(|k| at + side * sails * k).into_iter().find(clear)).flatten();
    let phase = (at.x * 0.37 + at.z * 0.11).rem_euclid(TAU);
    let rolls = match name {
        "paddle_steamer" => 0.25,
        "swan_a" | "canoe" | "rowing_boat" => 0.4,
        _ => 1.0,
    };
    Some(Afloat { home, round: round.map(|c| (c, sails)), speed, phase, sky: name == "balloon", rolls })
}

pub fn gulls(commands: &mut Commands, root: Entity, map: &HoleMap, yard: &Yard) {
    if !map.land.has_sea() || yard.parts("seagull").is_none() {
        return;
    }
    let mut rng = Rng::new(map.sites.len() as u64 * 31 + map.length() as u64);
    let mut r = |a: f64, b: f64| (a + (b - a) * rng.unit()) as f32;
    let axis = map.land.axis();
    let sea = |x: f64| map.land.spot(axis.at(map.length() * 0.5) + DVec2::new(x, 0.0)).shore;
    let side = if sea(160.0) < sea(-160.0) { 1.0 } else { -1.0 };
    // One flock ahead of the tee and one by the green, both a little towards the sea.
    for (along, count) in [(72.0, 5), (map.length() - 20.0, 4)] {
        let p = axis.at(along) + DVec2::new(side * 26.0, 0.0);
        let ground = map.height(p.x, p.y).max(0.0) as f32;
        for _ in 0..count {
            let centre = Vec3::new(p.x as f32 + r(-16.0, 16.0), ground + r(9.0, 24.0), p.y as f32 + r(-20.0, 20.0));
            let turn = if r(0.0, 1.0) < 0.7 { 1.0 } else { -1.0 };
            let bird = Gull { centre, reach: r(13.0, 30.0), speed: turn * r(6.5, 8.5), phase: r(0.0, 60.0) };
            let e = commands.spawn((bird, Transform::default(), Visibility::default(), Name::new("gull"), ChildOf(root))).id();
            for (shape, parts) in yard.shapes("seagull") {
                for (mesh, mat, t) in parts {
                    let mut c = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *t, ChildOf(e)));
                    if let Some(s) = shape {
                        c.insert(s);
                    }
                    if t.translation.x.abs() > 0.005 {
                        c.insert(Wing(t.translation.x.signum(), *t));
                    }
                }
            }
        }
    }
}

/// Where a boat is and how it leans after some seconds.
fn sail(a: &Afloat, t: f32) -> Transform {
    let mut p = a.home;
    if a.sky {
        p.translation += Vec3::new((t * 0.05 + a.phase).sin() * 9.0, (t * 0.08 + a.phase).sin() * 2.5, (t * 0.04).cos() * 7.0);
        p.rotate_y(t * 0.02);
        return p;
    }
    if let Some((c, r)) = a.round {
        // Forwards along its nose, which is +z.
        let out = a.home.translation - c;
        let ahead = (a.home.rotation * Vec3::Z).cross(out).y;
        let turn = Quat::from_rotation_y(-ahead.signum() * t * a.speed / r);
        p.translation = c + turn * out;
        p.rotation = turn * a.home.rotation;
    }
    let swell = |rate: f32, k: f32| (t * rate + a.phase * k).sin();
    p.translation.y += a.rolls * (0.07 * swell(0.9, 1.0) + 0.04 * swell(1.7, 2.3));
    p.rotation *=
        Quat::from_rotation_z(a.rolls * 0.045 * swell(0.75, 1.4)) * Quat::from_rotation_x(a.rolls * 0.025 * swell(1.05, 0.7));
    p
}

pub fn live(
    time: Res<Time>,
    mut boats: Query<(&Afloat, &mut Transform), (Without<Gull>, Without<Wing>)>,
    mut gulls: Query<(&Gull, &mut Transform, &Children), Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for (a, mut p) in &mut boats {
        *p = sail(a, t);
    }
    for (g, mut p, parts) in &mut gulls {
        let (at, bank) = soar(g, t);
        let ahead = soar(g, t + 0.1).0 - at;
        // Models face +z.
        *p = Transform::from_translation(at).looking_to(-ahead, Vec3::Y).with_scale(Vec3::splat(1.5));
        p.rotate_local_z(bank);
        let beat = flap(t + g.phase);
        for c in parts.iter() {
            if let Ok((w, mut wing)) = wings.get_mut(c) {
                *wing = w.1.with_rotation(Quat::from_rotation_z(w.0 * beat) * w.1.rotation);
            }
        }
    }
}

fn soar(g: &Gull, t: f32) -> (Vec3, f32) {
    let a = g.phase + t * g.speed / g.reach;
    let r = g.reach * (1.0 + 0.18 * (a * 0.7 + g.phase).sin());
    let at = g.centre + Vec3::new(a.cos() * r, 2.2 * (a * 1.3 + g.phase).sin(), a.sin() * r);
    (at, -0.38 * g.speed.signum())
}

/// Wing angle: a few beats, then a glide with the wings slightly raised.
fn flap(t: f32) -> f32 {
    let bout = (t % 7.0) / 2.6;
    let strength = if bout < 1.0 { (bout * PI).sin().sqrt() } else { 0.0 };
    0.12 + 0.5 * strength * (t * 17.0).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boats_sail_nose_first_and_come_round() {
        for side in [1.0f32, -1.0] {
            let home = Transform::from_xyz(40.0, 0.0, -20.0).with_rotation(Quat::from_rotation_y(0.8));
            let c = home.translation + home.rotation * Vec3::X * 30.0 * side;
            let a = Afloat { home, round: Some((c, 30.0)), speed: 2.0, phase: 0.0, sky: false, rolls: 1.0 };
            for t in [0.0, 11.0, 63.0] {
                let (p, q) = (sail(&a, t), sail(&a, t + 0.5));
                let went = (q.translation - p.translation).with_y(0.0).normalize();
                assert!(went.dot(p.rotation * Vec3::Z) > 0.98);
            }
            assert!((sail(&a, TAU * 15.0).translation - home.translation).with_y(0.0).length() < 0.1);
        }
    }
}
