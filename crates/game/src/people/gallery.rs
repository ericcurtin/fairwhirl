// SPDX-License-Identifier: Apache-2.0
//! Where spectators stand while somebody plays: out of the line, out of the swing,
//! and closing in behind once the ball is away.

use super::rig::Pose;
use crate::{app::Stage, play::Game};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// A spectator's own place and where they are now.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    home: Vec3,
    turn: f32,
    now: Vec3,
    to: Vec3,
    yaw: f32,
    step: f32,
    fresh: bool,
}

/// Room a player gets, metres: to each side of the line, around the ball, and behind for the swing.
const SIDE: f32 = 5.0;
const ROUND: f32 = 5.5;
const BEHIND: f32 = 12.0;
const WALK: f32 = 1.7;

/// Where somebody at `p` goes when a ball at `ball` is played along `f`.
pub fn aside(p: Vec3, ball: Vec3, f: Vec3, seed: u32) -> Vec3 {
    let r = Vec3::new(-f.z, 0.0, f.x);
    let q = p - ball;
    let (along, side) = (q.dot(f), q.dot(r));
    let need = if along > -1.0 { (SIDE + 0.17 * along.max(0.0)).max(if along < ROUND { ROUND } else { 0.0 }) } else { SIDE };
    if !(-BEHIND..=130.0).contains(&along) || side.abs() > need {
        return p;
    }
    // Those furthest in end up furthest back, so they do not pile up.
    let away = need + 0.3 + (need - side.abs()) * 0.35 + (seed % 7) as f32 * 0.16;
    p + r * (away * if side < 0.0 { -1.0 } else { 1.0 } - side)
}

impl Spot {
    pub fn new(at: &Transform) -> Self {
        let f = at.rotation * Vec3::Z;
        let turn = f.x.atan2(f.z);
        Self { home: at.translation, turn, now: at.translation, to: at.translation, yaw: turn, step: 0.0, fresh: true }
    }

    /// Moves on, and says how far the walk has come if there is one.
    pub fn follow(&mut self, game: Option<&Game>, turn: usize, seed: u32, dt: f32) -> Option<f32> {
        let mut face = self.turn;
        if let Some(g) = game {
            let ball = g.ball(turn);
            if matches!(g.stage, Stage::Aim | Stage::Swing) {
                self.to = aside(self.home, g.play(turn).ball.as_vec3(), g.aim_dir(), seed);
                // The picture cuts to the next shot, and they have walked meanwhile.
                self.fresh |= g.stage == Stage::Aim && g.clock < 0.12;
            }
            let d = (ball - self.now).with_y(0.0);
            if d.length() < 140.0 && d.length() > 1.0 {
                face = d.x.atan2(d.z);
            }
        } else {
            self.to = self.home;
        }
        if std::mem::take(&mut self.fresh) {
            (self.now, self.yaw) = (self.to, face);
            return None;
        }
        let d = (self.to - self.now).with_y(0.0);
        let walks = d.length() > 0.04;
        if walks {
            let go = d.normalize() * (WALK * dt).min(d.length());
            self.now += go;
            self.step += go.length() / 0.72;
            face = d.x.atan2(d.z);
        }
        let by = (face - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += by * (1.0 - (-dt * if walks { 7.0 } else { 2.2 }).exp());
        walks.then_some(self.step)
    }

    /// Whoever stands still is not touched, so that nothing has to be worked out again.
    pub fn place(&self, t: &mut Mut<Transform>, ground: impl Fn(Vec3) -> f32) {
        let turn = Quat::from_rotation_y(self.yaw);
        if t.translation.distance_squared(self.now.with_y(t.translation.y)) > 1e-8 || t.rotation.angle_between(turn) > 1e-3 {
            **t = Transform { translation: self.now.with_y(ground(self.now)), rotation: turn, scale: t.scale };
        }
    }
}

/// Legs of somebody walking, `s` in steps.
pub fn walk(p: &mut Pose, s: f32) {
    for (i, foot) in p.feet.iter_mut().enumerate() {
        let a = (s + i as f32) * PI;
        foot.at.z += a.cos() * 0.24;
        foot.at.y += (-a.sin()).max(0.0) * 0.09;
        foot.heel += (-a.cos()).max(0.0) * 26.0;
    }
    p.hips.y -= 0.02 + 0.015 * (s * TAU).cos();
    p.look = Vec3::Z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_steps_out_of_the_line() {
        let ball = Vec3::new(40.0, 0.0, -150.0);
        for heading in [0.0f32, 0.7, 2.4, -1.9] {
            let f = Vec3::new(heading.sin(), 0.0, -heading.cos());
            let r = Vec3::new(-f.z, 0.0, f.x);
            for i in 0..4000u32 {
                let p = ball + Vec3::new((i % 80) as f32 * 0.8 - 32.0, 0.0, (i / 80) as f32 * 2.0 - 50.0);
                let q = aside(p, ball, f, i) - ball;
                let (along, side) = (q.dot(f), q.dot(r).abs());
                assert!(q.length() > SIDE - 0.01, "too near the ball: {q}");
                assert!(!(along > 0.0 && along < 130.0 && side < SIDE + 0.17 * along - 0.01), "in the line: {q}");
                // Nobody walks who has no reason to.
                let (a, s) = ((p - ball).dot(f), (p - ball).dot(r).abs());
                assert!(a > -BEHIND - 0.01 && s < 28.0 || aside(p, ball, f, i) == p);
            }
        }
    }
}
