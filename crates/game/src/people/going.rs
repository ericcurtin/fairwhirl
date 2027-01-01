// SPDX-License-Identifier: Apache-2.0
//! How golfers get to the ball, from whatever they did before, and back to it when a club is let down without a shot.

use super::{
    moves::{Stance, smooth, v},
    rig::{Foot, Hand, Pose},
    swing_pose,
};
use crate::play::Motion;
use bevy::prelude::*;
use fairwhirl_core::Club;
use std::f32::consts::PI;

/// Seconds on the way to the ball. Whoever pulls meanwhile gets there faster.
const LONG: f32 = 1.15;
const HURRY: f32 = 2.6;

/// Where a golfer is between two things to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Going {
    /// At the ball, or on the way there.
    there: bool,
    /// The pose they set out from, and how long ago.
    way: Option<(Pose, f32)>,
    /// How far back the club is.
    pull: f32,
    /// Behind the finger that pulls.
    late: bool,
    club: Option<Club>,
}

impl Going {
    /// What a golfer wants in this frame, and how fast. `now` is the pose of the last frame, `want` what the motion alone
    /// asks for, all of it for a right-handed player.
    pub fn go(&mut self, st: &Stance, motion: Motion, t: f32, now: Option<&Pose>, want: (Pose, f32), dt: f32) -> (Pose, f32) {
        let hurry = match motion {
            Motion::Address => 1.0,
            Motion::Back(_) | Motion::Flick(..) => HURRY,
            // The strike is decided: there when the club meets the ball.
            Motion::Down(left, _) if self.way.is_some() => {
                let s = self.way.map_or(0.0, |w| w.1);
                ((LONG - s) / left.max(dt)).max(HURRY)
            }
            _ => 0.0,
        };
        if hurry == 0.0 {
            *self = default();
            return want;
        }
        // Another club is taken in front of the body too.
        if !self.there || self.club != Some(st.club) {
            *self = Self {
                there: true,
                way: now.map(|p| {
                    // A club that stands on the ground is held again.
                    let p = p.lifted(st.make.len / st.size);
                    (p.with(|p| p.root_yaw = (p.root_yaw + 180.0).rem_euclid(360.0) - 180.0), 0.0)
                }),
                club: Some(st.club),
                ..default()
            };
        }
        let (mut want, mut rate) = want;
        match motion {
            Motion::Back(p) => {
                // First to the ball, then after the finger.
                self.late |= self.way.is_some();
                let goal = if self.way.is_some() { p.min(0.05) } else { p };
                let most = if self.late { 2.0 * dt } else { 9.0 };
                self.pull += (goal - self.pull).clamp(-4.0 * dt, most);
                self.late &= self.way.is_some() || self.pull < p - 1e-3;
                if self.pull != p {
                    want = swing_pose(st, st.style, Motion::Back(self.pull), t).0;
                }
            }
            Motion::Flick(k, p) => self.pull = p * (1.0 - k),
            // Let down the way it came.
            _ if self.pull > 0.0 => {
                self.pull = (self.pull - dt * (0.5 + 1.6 * self.pull)).max(0.0);
                (want, rate) = (swing_pose(st, st.style, Motion::Back(self.pull), t).0, 14.0);
            }
            _ => {}
        }
        if let Some((from, s)) = &mut self.way {
            *s += dt * hurry;
            if *s < LONG {
                return (to_ball(from, &want, *s / LONG), 45.0);
            }
            self.way = None;
        }
        (want, rate)
    }

    /// Something else comes first.
    pub fn stop(&mut self) {
        *self = default();
    }
}

/// How the club lies in space.
fn lie(p: &Pose) -> Quat {
    let down = p.shaft.normalize_or(Vec3::NEG_Y);
    let face = p.club_face.reject_from(down).normalize_or(down.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(face, -down, face.cross(-down)))
}

/// Between two poses at the ball and away from it, `u` from 0 to 1. First the club comes round the front in one hand while
/// they step up, then they bend and lay it behind the ball.
fn to_ball(from: &Pose, to: &Pose, u: f32) -> Pose {
    let part = |a: f32, b: f32| smooth(((u - a) / (b - a)).clamp(0.0, 1.0));
    let (ahead, down) = (part(0.0, 0.55), part(0.42, 1.0));
    let mut p = from.mix(to, part(0.12, 0.95));
    p.look = from.look.lerp(to.look, part(0.0, 0.5));

    // The club: from behind over the shoulder it comes up first.
    let front = Pose { shaft: v(0.20, -0.62, 0.76), club_face: v(1.0, 0.0, 0.0), ..*to };
    let up = Pose { shaft: v(0.35, 0.80, 0.45), club_face: v(1.0, 0.0, 0.0), ..*to };
    let behind = part(0.0, 0.30) * smooth((from.shaft.y / 0.4).clamp(0.0, 1.0));
    let q = lie(from).slerp(lie(&up), behind).slerp(lie(&front), if behind > 0.0 { part(0.15, 0.60) } else { ahead });
    let q = q.slerp(lie(to), down);
    (p.shaft, p.club_face) = (q * Vec3::NEG_Y, q * Vec3::X);
    let raised = v(0.0, 0.10, 0.10) * (behind * (1.0 - ahead));
    p.grip = (from.grip.lerp(v(0.20, 1.00, 0.40), ahead) + raised).lerp(to.grip, down);

    // A free hand waits in front and takes hold when the club is there, and one that is far away goes round the outside.
    // Without a club in it the lead hand takes that up first.
    let (held, other) = (from.hands[0].lock > 0.5, from.hands[1].lock > 0.5);
    let takes = [if held { 1.0 } else { part(0.08, 0.40) }, part(0.58, 0.95)];
    for (s, side) in [(0, 1.0), (1, -1.0)] {
        let (a, b) = (from.hands[s], to.hands[s]);
        let at = v(side * 0.15, 0.94, 0.34);
        // First down beside the body, then to the front.
        let far = ((a.at.distance(at) - 0.15) / 0.4).clamp(0.0, 1.0);
        let beside = v(side * 0.46, 1.08, 0.20);
        let lets_go = if s == 1 && other && !held { 1.0 - part(0.40, 0.60) } else { 1.0 - part(0.0, 0.25) };
        let waits = Hand { palm: v(-side, 0.0, 0.0), fingers: v(0.0, -0.5, 0.85), ..default() };
        // Out to the side and round to the front, never backwards.
        let out = Hand { palm: v(-side, 0.0, 0.2), fingers: v(side * 0.3, 0.8, 0.5), ..default() };
        let (fingers, palm) = a.turned(&out, part(0.0, 0.36) * far);
        let (fingers, palm) = Hand { fingers, palm, ..default() }.turned(&waits, part(0.20 * far, 0.62));
        p.hands[s] = Hand {
            at: a.at.lerp(beside, part(0.0, 0.36) * far).lerp(at, part(0.26 * far, 0.62)),
            palm,
            fingers,
            curl: a.curl + (0.35 - a.curl) * ahead,
            point: 0.0,
            count: 0.0,
            lock: (a.lock * lets_go).max(b.lock * takes[s]),
            chin: a.chin * (1.0 - part(0.0, 0.30)),
            by: a.by,
            // The elbow of the hold comes with the hold.
            elbow: a.elbow.lerp(b.elbow, ahead * takes[s]) + v(side, 0.0, 0.0) * far * (ahead * PI).sin(),
        };
    }
    p.swing = from.swing + (to.swing - from.swing) * down;

    // The feet step one after the other and stand between the steps.
    let round = |deg: f32| Quat::from_rotation_y(deg.to_radians());
    for (s, k) in [(0, (0.42, 0.78)), (1, (0.10, 0.46))] {
        let at = |p: &Pose| p.root + round(p.root_yaw) * p.feet[s].at;
        let (a, b, k) = (at(from), at(to), ((u - k.0) / (k.1 - k.0)).clamp(0.0, 1.0));
        let step = ((a - b).with_y(0.0).length() - 0.01).max(0.0) * 0.5;
        let way = a.lerp(b, smooth(k)) + Vec3::Y * step.min(0.05) * (k * PI).sin();
        let turn = |p: &Pose| p.root_yaw + p.feet[s].yaw;
        let yaw = turn(from) + (turn(to) - turn(from)) * smooth(k);
        let heel =
            from.feet[s].heel + (to.feet[s].heel - from.feet[s].heel) * smooth(k) + step.min(0.05) * 260.0 * (k * PI).sin();
        p.feet[s] = Foot { at: round(-p.root_yaw) * (way - p.root), yaw: yaw - p.root_yaw, heel };
    }
    p
}
