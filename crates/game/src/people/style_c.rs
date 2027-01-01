// SPDX-License-Identifier: Apache-2.0
//! Two golfers and how they move: the tea grower, whose club never stops, and the shearer, who chops.

use super::{
    Actor,
    moves::*,
    rig::{Foot, Hand, Pose, Skeleton, Solved, play},
    style_b::eased,
};
use crate::play::{Feeling, Motion};
use bevy::{platform::collections::HashMap, prelude::*};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;
use std::f32::consts::{PI, TAU};

/// Things that can be in a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pot,
    Cup,
}

const TOOLS: [Tool; 2] = [Tool::Pot, Tool::Cup];

/// A hat that is not on the head.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hat {
    /// 0 on the head, 1 at its own place.
    pub off: f32,
    pub at: Vec3,
    /// Degrees: turn, lean forward, lean to the own left.
    pub turn: Vec3,
    /// 1 is trodden flat.
    pub flat: f32,
    /// 0 where a pose says nothing about its place.
    pub told: f32,
}

/// What only some people have, blended like the rest of a pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub hat: Hat,
    /// How much each tool is in the left and in the right hand.
    pub holds: [[f32; 2]; 2],
    /// Tea on its way: from where, and how far down.
    pub tea: Vec3,
    pub falls: f32,
}

impl Own {
    pub fn add(&mut self, o: &Own, w: f32) {
        self.hat.off += o.hat.off * w;
        self.hat.at += o.hat.at * w;
        self.hat.turn += o.hat.turn * w;
        self.hat.flat += o.hat.flat * w;
        self.hat.told += o.hat.told * w;
        for (a, b) in self.holds.as_flattened_mut().iter_mut().zip(o.holds.as_flattened()) {
            *a += b * w;
        }
        self.tea += o.tea * w;
        self.falls += o.falls * w;
    }

    pub fn mirror(&self) -> Own {
        let x = |v: Vec3| v * Vec3::new(-1.0, 1.0, 1.0);
        let hat = Hat { at: x(self.hat.at), turn: self.hat.turn * Vec3::new(-1.0, 1.0, -1.0), ..self.hat };
        Own { hat, holds: self.holds.map(|[l, r]| [r, l]), tea: x(self.tea), ..*self }
    }
}

fn hat(p: &mut Pose, off: f32, at: Vec3, turn: Vec3) {
    p.own.hat = Hat { off, at, turn, flat: 0.0, told: 1.0 };
}

// The swing.

/// Changes the key positions both of them swing through.
pub fn key(st: &Stance, n: usize, p: Pose) -> Pose {
    let face = |p: &mut Pose| p.club_face = st.face(p.shaft);
    match st.style {
        // Wide and round, never far, weight always moving.
        SwingStyle::Flow => p.with(|p| {
            p.hips.y -= 0.015;
            match n {
                1 => p.taut = 1.0,
                2 => {
                    p.grip = v(-0.34, 0.89, 0.34);
                    p.chest.x = -30.0;
                    p.hips.x = -0.05;
                }
                3 => {
                    p.grip = v(-0.50, 1.19, 0.25);
                    p.chest.x = -61.0;
                    p.shaft = v(-0.38, 0.88, -0.28).normalize();
                    p.hips.x = -0.075;
                    p.feet[0].heel = 10.0;
                    face(p);
                }
                4 => {
                    p.grip = v(-0.40, 1.50, 0.06);
                    p.shaft = v(0.42, 0.72, -0.55).normalize();
                    p.chest.x = -84.0;
                    p.hips.x = -0.085;
                    p.feet[0].heel = 20.0;
                    face(p);
                }
                5 => {
                    p.grip = v(-0.50, 1.14, 0.12);
                    p.shaft = v(-0.35, 0.80, -0.48).normalize();
                    p.hips.x = 0.0;
                    face(p);
                }
                8 => {
                    p.grip = v(0.47, 0.93, 0.40);
                    p.hips.x = 0.11;
                }
                _ => {}
            }
        }),
        // Straight up and straight down again.
        SwingStyle::Axe => p.with(|p| match n {
            1 => p.taut = 1.0,
            2 => {
                p.grip = v(-0.13, 1.08, 0.46);
                p.shaft = v(-0.62, 0.66, 0.42).normalize();
                p.chest = v(-18.0, 30.0, 0.0);
                p.hip.x = -6.0;
                face(p);
            }
            3 => {
                p.grip = v(-0.25, 1.44, 0.40);
                p.shaft = v(-0.20, 0.97, 0.06).normalize();
                p.chest = v(-34.0, 18.0, 2.0);
                p.hip.x = -14.0;
                p.hips = v(-0.03, -0.09, -0.06);
                face(p);
            }
            4 => {
                p.grip = v(-0.25, 1.86, 0.08);
                p.shaft = v(0.25, 0.62, -0.74).normalize();
                p.chest = v(-40.0, -7.0, 4.0);
                p.hip = v(-16.0, -2.0, 0.0);
                p.hips = v(-0.02, -0.045, 0.02);
                p.feet[0].heel = 26.0;
            }
            5 => {
                p.grip = v(-0.27, 1.44, 0.36);
                p.shaft = v(-0.30, 0.95, -0.12).normalize();
                p.chest = v(-30.0, 26.0, -2.0);
                p.hips = v(0.03, -0.14, -0.08);
                face(p);
            }
            6 => {
                p.grip = v(-0.13, 0.96, 0.34);
                p.shaft = v(-0.82, 0.38, -0.16).normalize();
                p.chest = v(-10.0, 41.0, -6.0);
                p.hips = v(0.05, -0.11, -0.09);
                face(p);
            }
            7 => {
                p.hips += v(-0.03, -0.055, -0.02);
                p.chest.y += 4.0;
                p.feet[1].heel = 6.0;
            }
            _ => {}
        }),
        _ => p,
    }
}

/// Stands to the ball in their own way.
pub fn address(st: &Stance, p: &mut Pose) {
    let putt = st.club == Club::Putter;
    match st.style {
        SwingStyle::Flow => {
            p.feet[0].yaw += 4.0;
            p.feet[1].yaw -= 8.0;
            p.face = face(&[(SMIRK, 0.25)]);
        }
        SwingStyle::Axe if !putt => {
            p.feet[0].at.x += 0.09;
            p.feet[1].at.x -= 0.09;
            p.feet[0].yaw += 8.0;
            p.feet[1].yaw -= 15.0;
            p.hips.y -= if st.club.is_wood() { 0.045 } else { 0.034 };
            p.hips.z -= 0.02;
        }
        SwingStyle::Axe => {
            // Toes in over a putt, tongue between the teeth.
            p.feet[0].yaw = -2.0;
            p.feet[1].yaw = 2.0;
            p.feet[0].at.x += 0.05;
            p.feet[1].at.x -= 0.05;
            p.chest.y += 4.0;
            p.face = face(&[(JAW, 0.12), (SMIRK, 0.5), (BROWS, 0.5)]);
        }
        _ => {}
    }
}

/// Small habits while the club is at the ball or in the air.
pub fn habit(st: &Stance, m: Motion, t: f32, p: &mut Pose) {
    let putt = st.club == Club::Putter;
    match (st.style, m) {
        (SwingStyle::Flow, Motion::Address) => {
            // Breathes, and now and then draws a circle with the head of the club.
            let air = (t * 1.25).sin();
            p.chest.y -= 1.2 * air;
            p.hips.x += 0.022 * (t * 0.62).sin();
            p.hips.y += 0.006 * air;
            let u = t.rem_euclid(7.0);
            if !putt && u < 2.4 {
                let k = smooth(u / 0.3) * smooth((2.4 - u) / 0.3);
                let a = u / 2.4 * TAU * 2.0;
                p.shaft += v(-0.09 + 0.09 * a.cos(), 0.05 - 0.04 * a.cos(), 0.09 * a.sin()) * k;
            } else if u > 4.4 && u < 6.2 {
                let k = smooth((u - 4.4) / 0.4) * smooth((6.2 - u) / 0.4);
                p.look = p.look.lerp(v(0.95, 0.02, 0.35), k);
            }
        }
        (SwingStyle::Flow, Motion::Back(pull)) if !putt => {
            // Never quite still: the circle goes on at the top.
            let k = smooth((pull - 0.25) / 0.5);
            let a = t * 2.3;
            p.grip += v(a.cos() * 0.030, a.sin() * 0.030, 0.0) * k;
            p.shaft += v(-a.sin() * 0.10, 0.0, a.cos() * 0.10) * k;
            p.hips.x += a.sin() * 0.012 * k;
        }
        (SwingStyle::Axe, Motion::Address) => {
            // Treads himself in, then measures the blow twice.
            let u = t.rem_euclid(5.6);
            let tread = smooth(u / 0.2) * smooth((1.5 - u) / 0.2);
            p.hip.x += (t * 12.0).sin() * 9.0 * tread;
            p.hips.x += (t * 12.0).sin() * 0.022 * tread;
            for (s, f) in p.feet.iter_mut().enumerate() {
                f.heel += (t * 12.0 + s as f32 * PI).sin().max(0.0) * 16.0 * tread;
            }
            if !putt && (2.6..4.0).contains(&u) {
                let k = ((u - 2.6) / 0.7).fract();
                let up = (k * PI).sin();
                p.grip.y += 0.13 * up;
                p.grip.z += 0.05 * up;
                p.shaft += v(-0.22, 0.30, 0.06) * up;
                p.chest.y -= 5.0 * up;
            }
        }
        (SwingStyle::Axe, Motion::Back(pull)) if !putt => {
            // It shakes a little up there.
            let k = smooth((pull - 0.7) / 0.3);
            p.grip += v((t * 31.0).sin(), (t * 27.0).cos(), 0.0) * 0.006 * k;
            p.face = face(&[(ANGRY, 0.7 * k), (JAW, 0.25 * k)]);
        }
        _ => {}
    }
}

/// After the strike.
pub fn through(st: &Stance, t: f32, power: f32) -> Option<Pose> {
    if st.club == Club::Putter {
        return None;
    }
    let p = power.clamp(0.25, 1.0);
    match st.style {
        SwingStyle::Axe => {
            let hit = st.key(7);
            let loose = |at: Vec3, out: Vec3| Hand { at, palm: v(0.0, -1.0, 0.3), fingers: out, curl: 0.25, ..default() };
            // The blow goes on into the ground, then the lead arm carries the club away on its own.
            let dig = hit.mix(&st.key(8), 0.40 + 0.35 * p).with(|q| {
                q.hips = hit.hips + v(0.02, 0.01, 0.0);
                q.face = face(&[(ANGRY, 0.9), (JAW, 0.6)]);
            });
            let away = st.key(9).with(|q| {
                q.hands[1] = loose(v(-0.30, 1.02, 0.46), v(-0.4, 0.1, 0.9));
                q.grip = v(0.66, 1.18, 0.28);
                q.shaft = v(0.86, 0.46, -0.10).normalize();
                q.chest = v(46.0, 14.0, -8.0);
                q.hip.x = 40.0;
                q.hips = v(0.10, -0.07, -0.05);
                q.feet[1] = Foot { at: q.feet[1].at + v(-0.10, 0.0, 0.0), yaw: -6.0, heel: 30.0 };
                q.feet[0].at.x += 0.13;
                q.face = face(&[(JAW, 0.7), (ANGRY, 0.4)]);
            });
            let end = away.with(|q| {
                q.grip = v(0.62, 1.52, 0.06);
                q.shaft = v(0.55, 0.80, -0.22).normalize();
                q.hands[1] = loose(v(-0.70, 1.30, -0.10), v(-0.95, 0.25, -0.1));
                q.chest = v(58.0, -2.0, -12.0);
                q.hips = v(0.12, -0.10, 0.0);
                q.look = v(0.96, 0.16, 0.20);
                q.face = face(&[(SMILE, 0.6), (JAW, 0.5), (BROWS, 0.5)]);
            });
            let sway = end.with(|q| {
                q.grip.y -= 0.07;
                q.hips.x -= 0.03;
                q.hands[1].at.y -= 0.10;
            });
            let easy = lean().with(|q| {
                q.root_yaw = 55.0;
                q.look = v(0.5, 0.14, 0.86);
                // A hand at the brim to see where it went.
                q.hands[1] = brim(1);
            });
            // The club comes round on the outside, the free hand in front.
            let round = end.mix(&easy, 0.5).with(|q| {
                q.stands = 0.0;
                q.chest = v(20.0, -2.0, -4.0);
                q.grip = v(0.62, 1.30, 0.34);
                q.shaft = v(0.86, 0.10, 0.50).normalize();
                q.hands[1] = loose(v(-0.50, 1.46, 0.34), v(-0.2, 0.9, 0.4));
            });
            // Both hands go with it until the arms are long.
            let reach = dig.mix(&st.key(9), 0.45).with(|q| q.face = dig.face);
            let end = dig.mix(&end, 0.45 + 0.55 * smooth((p - 0.3) / 0.35));
            Some(play(
                &[
                    (0.0, hit),
                    (0.08, dig),
                    (0.21, reach),
                    (0.36, reach.mix(&away, 0.5 + 0.5 * p)),
                    (0.58, end),
                    (0.86, sway),
                    (1.10, end),
                    (1.80, end),
                    (2.20, round),
                    (2.70, easy),
                    (9.0, easy),
                ],
                t,
            ))
        }
        _ => None,
    }
}

// Standing about.

/// Stands the club on the ground, with the end of its grip about where `grip` says.
fn ground(p: &mut Pose, grip: Vec3, down: Vec3) {
    p.shaft = down.normalize();
    p.grip = grip + p.shaft / p.shaft.y.abs() * grip.y;
    p.stands = 1.0;
}

/// Both hands on the club, planted in front. `k` leans on it.
fn rest(k: f32) -> Pose {
    eased(
        stand().with(|p| {
            p.hands[0].lock = 1.0;
            p.hands[1].lock = 1.0;
            ground(p, v(0.03, 1.00, 0.36), v(0.0, -1.0, 0.10));
            p.chest = v(0.0, 6.0 + 9.0 * k, 0.0);
            p.feet =
                [Foot { at: v(0.10, 0.0, 0.10), yaw: 18.0, heel: 0.0 }, Foot { at: v(-0.10, 0.0, 0.10), yaw: -18.0, heel: 0.0 }];
            p.face = face(&[(SMIRK, 0.35)]);
        }),
        [-0.040, -0.083, 0.126, -0.942, 0.707, 0.130, 2.332, -1.279, 0.152, 1.353, 0.082, -0.012],
        [-0.161, -0.046, 0.026, -0.795, 0.881, 1.582, -1.132, 0.406, 0.517, 1.583, -1.979, 1.671, -0.181],
    )
}

/// The club stands beside her on its own. It would not dare to fall.
fn free() -> Pose {
    eased(
        rest(0.0).with(|p| {
            p.hands = stand().hands;
            ground(p, v(0.56, 1.00, 0.30), v(0.02, -1.0, 0.03));
        }),
        [0.017, 0.0, 0.012, -0.208, 0.074, -0.962, -1.149, 1.148, 0.952, -1.408, -0.696, 0.200],
        [0.015, 0.007, 0.0, 0.012, 0.085, -0.049, 0.065, 0.074, -0.060, 0.008, -0.354, 0.005, 0.003],
    )
}

/// One hand still on its end.
fn beside() -> Pose {
    eased(
        free().with(|p| p.hands[0].lock = 1.0),
        [0.0, 0.0, 0.0, 0.116, -0.131, 0.330, -0.006, -0.021, -0.006, 0.0, 0.0, 0.0],
        [-0.045, 0.028, 0.052, 0.010, -0.009, -0.005, 0.103, -0.167, -0.126, 0.204, 0.297, -0.265, 0.019],
    )
}

/// A hand on the end of the club, as on the handle of an axe.
fn lean() -> Pose {
    super::style_b::eased(
        stand().with(|p| {
            p.hands[0].lock = 1.0;
            ground(p, v(0.52, 1.00, 0.28), v(-0.04, -1.0, 0.03));
            p.feet =
                [Foot { at: v(0.21, 0.0, 0.10), yaw: 24.0, heel: 0.0 }, Foot { at: v(-0.21, 0.0, 0.08), yaw: -24.0, heel: 0.0 }];
            p.hips = v(0.03, -0.02, 0.02);
            p.hip.z = -3.0;
            p.chest = v(0.0, -3.0, 2.0);
            p.face = face(&[(SMILE, 0.6)]);
        }),
        [-0.028, 0.013, 0.036, -0.277, -0.265, 0.221, 0.215, -0.008, -0.077, 0.101, 0.005, 0.130],
        [0.0; 13],
    )
}

/// Fingers at the brim of a hat.
fn brim(s: usize) -> Hand {
    let k = if s == 0 { 1.0 } else { -1.0 };
    Hand {
        at: v(0.15 * k, 1.69, 0.21),
        palm: v(-0.5 * k, -0.3, -0.8),
        fingers: v(-0.55 * k, 0.75, -0.1),
        curl: 0.45,
        elbow: v(0.7 * k, 0.2, 0.3),
        ..default()
    }
}

pub fn wait(style: SwingStyle, t: f32) -> Option<Pose> {
    let sway = (t * 0.55).sin();
    match style {
        SwingStyle::Flow => Some(beside().with(|p| {
            p.hips.x += 0.020 * sway;
            p.chest.y += 1.2 * (t * 1.25).sin();
            p.look = v(0.30 * (t * 0.27).sin(), -0.02, 1.0);
        })),
        SwingStyle::Axe => Some(lean().with(|p| p.hands[1] = thumb()).with(|p| {
            p.hips.x += 0.03 * sway;
            p.hip.z += 2.5 * sway;
            p.look = v(0.45 * (t * 0.43).sin(), -0.02, 1.0);
        })),
        _ => None,
    }
}

/// A thumb in the waistband.
fn thumb() -> Hand {
    Hand {
        at: v(-0.275, 0.97, 0.11),
        palm: v(0.9, 0.0, -0.3),
        fingers: v(0.25, -0.9, 0.35),
        curl: 0.5,
        elbow: v(-0.8, 0.2, -0.4),
        ..default()
    }
}

/// After the entrance: one thing after another.
pub fn stroll(style: SwingStyle, t: f32) -> Option<Pose> {
    let still = wait(style, t)?;
    let flow = style == SwingStyle::Flow;
    let u = t.rem_euclid(if flow { 12.6 } else { 14.4 });
    let part = |from: f32, long: f32, f: &dyn Fn(f32) -> Pose| {
        let k = smooth((u - from) / 0.35) * smooth((from + long - u) / 0.45);
        (k > 0.0).then(|| still.mix(&f((u - from).max(0.0)), k))
    };
    let p = if flow {
        part(0.25, 3.25, &wheel).or_else(|| part(3.6, 5.8, &tea)).or_else(|| part(9.7, 2.6, &tip))
    } else {
        part(0.3, 2.7, &smarten)
            .or_else(|| part(3.3, 4.7, &|t| shear(t, true)))
            .or_else(|| part(8.3, 2.9, &|t| toss(t, 0.0)))
            .or_else(|| part(11.5, 2.6, &scratch))
    };
    let mut p = p.unwrap_or(still);
    if !flow {
        // He just fits below the top of the page.
        p.hips.y -= 0.05;
        // His hat comes off and on again a little lower.
        let low = 0.03 * smooth((u - 8.3) / 0.35) * smooth((11.2 - u) / 0.45);
        p.hips.y -= low;
        p.hands[1].at.y -= low;
        p.own.hat.at.y -= low;
        if u > 3.3 && u < 8.0 {
            let over = (p.hands[1].at.y - 1.60).max(0.0);
            p.hands[1].at.y -= over;
            p.own.hat.at.y -= over;
        }
    }
    Some(p)
}

/// The club out beside her, and her eyes on it, `a` round from hanging down.
fn ring(a: f32) -> Pose {
    beside()
        .with(|p| {
            p.stands = 0.0;
            p.grip = v(0.52, 1.12, 0.20);
            p.shaft = v(0.20, -1.0, 0.10).normalize();
            p.chest = v(-6.0, 2.0, 0.0);
            p.look = v(0.45, -0.05, 0.9);
            p.face = face(&[(SMIRK, 0.7)]);
        })
        .with(|p| {
            let (s, c) = a.sin_cos();
            p.shaft = v(0.20, -c, s).normalize();
            p.club_face = v(0.0, s, c);
            p.look.y += 0.16 * (1.0 - c);
            p.chest.y -= 2.0 * (1.0 - c);
            p.baton = 1.0;
        })
}

/// One slow turn of the wheel, up behind her and down in front.
fn wheel(t: f32) -> Pose {
    let k = smooth(t / 0.65) * smooth((3.25 - t) / 0.55);
    let turn = ((t - 0.40) / 2.35).clamp(0.0, 1.0);
    beside().mix(&ring(-TAU * smooth(turn)), k)
}

/// She comes in on a turn, puts the club down where it stays, and has a cup in her hand.
pub fn whirl(t: f32) -> Pose {
    let out = |yaw: f32, low: f32, step: f32| {
        stand().with(|p| {
            p.root_yaw = yaw;
            p.root.x = -0.30 * (yaw / 330.0);
            p.hands[0].lock = 1.0;
            p.hands[1].lock = 1.0;
            p.grip = v(0.12, 1.10 - 0.14 * low, 0.52);
            p.shaft = v(0.30, 0.06 - 0.45 * low, 0.95).normalize();
            p.club_face = v(0.95, 0.0, -0.30);
            p.hips = v(0.0, -0.05 - 0.05 * low, -0.02);
            p.chest = v(16.0, 7.0, 0.0);
            p.feet = [
                Foot { at: v(0.12, 0.12 * step.max(0.0), 0.12), yaw: 14.0, heel: 30.0 * step.max(0.0) },
                Foot { at: v(-0.12, 0.12 * (-step).max(0.0), 0.06), yaw: -14.0, heel: 30.0 * (-step).max(0.0) },
            ];
            p.look = v(0.25, 0.0, 1.0);
            p.face = face(&[(SMIRK, 0.6)]);
        })
    };
    let set = eased(
        beside().with(|p| {
            p.hips.y = -0.05;
            p.chest = v(12.0, 5.0, 4.0);
            p.look = v(0.40, -0.10, 1.0);
            p.face = face(&[(SMIRK, 0.8)]);
        }),
        [0.0, 0.0, 0.0, -0.011, -0.007, 0.008, 0.006, -0.001, 0.035, 0.038, -0.019, -0.011],
        [0.0, 0.001, 0.0, 0.002, 0.001, 0.001, 0.008, 0.004, 0.002, -0.006, -0.013, 0.013, 0.002],
    );
    let cup_ = |at: Vec3, f: [f32; 11]| {
        free().with(|p| {
            p.hands[0] = cup(at);
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.095, 0.0, -0.02);
            p.hands[1].curl = 0.85;
            p.own.holds = [[0.0, 0.0], [1.0, 0.0]];
            p.look = v(0.0, 0.04, 1.0);
            p.face = f;
        })
    };
    // From the grass in front to her side, the free hand lets go.
    let down = eased(
        set.with(|p| {
            p.stands = 0.0;
            p.hands[1] =
                Hand { at: v(-0.34, 1.10, 0.30), palm: v(0.9, 0.0, -0.4), fingers: v(0.15, 0.85, 0.35), curl: 0.3, ..default() };
            p.grip = v(0.42, 1.16, 0.46);
            p.shaft = v(0.24, -0.80, 0.50).normalize();
        }),
        [0.002, 0.002, -0.001, -0.060, -0.004, 0.019, 0.084, -0.012, -0.029, -0.026, -0.003, -0.006],
        [0.0; 13],
    );
    let hold = eased(
        cup_(v(0.20, 1.24, 0.38), face(&[(SMIRK, 0.8)])),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.018, -0.005, 0.023, 0.0, 0.0, 0.0],
        [0.0; 13],
    );
    let cheers = eased(
        cup_(v(0.31, 1.52, 0.38), face(&[(SMILE, 0.9), (SMIRK, 0.4), (BROWS, 0.4)])),
        [0.001, -0.001, 0.001, -0.107, 0.105, -0.015, -0.066, 0.387, -0.312, 0.002, -0.003, -0.049],
        [0.004, 0.002, 0.004, -0.021, -0.005, 0.006, 0.033, -0.006, -0.023, 0.021, -0.087, -0.084, 0.0],
    );
    let away = hold.mix(&beside(), 0.5);
    play(
        &[
            (0.0, out(-330.0, 0.0, 0.2)),
            (0.22, out(-240.0, 0.1, 1.0)),
            (0.44, out(-140.0, 0.2, -1.0)),
            (0.66, out(-50.0, 0.5, 1.0)),
            (
                0.90,
                eased(
                    out(0.0, 1.0, 0.0),
                    [0.001, 0.001, -0.001, -0.041, 0.088, 0.049, -0.018, 0.041, -0.003, -0.111, 0.035, 0.013],
                    [0.0; 13],
                ),
            ),
            (1.06, down),
            (1.22, set),
            (1.30, set),
            (1.52, hold),
            (1.84, cheers),
            (2.12, away),
            (2.34, beside()),
            (9.0, beside()),
        ],
        t,
    )
}

/// He skids in, jumps, and drives the club into the grass like an axe. The hat takes a moment longer.
pub fn chop(t: f32) -> Pose {
    let glad = face(&[(LAUGH, 0.8), (JAW, 0.5), (BROWS, 0.5)]);
    let arm = |x: f32, y: f32, z: f32| fist(v(-x, y, z), v(-0.2, 0.9, 0.3));
    let base = lean().with(|p| {
        p.stands = 0.0;
        p.face = glad;
    });
    let run = |s: f32, x: f32, z: f32| {
        super::style_b::eased(
            base.with(|p| {
                p.root = v(x, 0.03, z);
                p.root_yaw = 24.0;
                p.hips = v(0.0, -0.08, 0.04);
                p.hip.y = 9.0;
                p.chest = v(12.0 * s, 16.0, 0.0);
                let (a, b) = if s > 0.0 { (0, 1) } else { (1, 0) };
                p.feet[a] = Foot { at: v(if a == 0 { 0.13 } else { -0.13 }, 0.16, 0.36), yaw: 0.0, heel: 0.0 };
                p.feet[b] = Foot { at: v(if b == 0 { 0.13 } else { -0.13 }, 0.02, -0.26), yaw: 0.0, heel: 46.0 };
                p.hands[1] = arm(0.34, 1.12, 0.10 + 0.22 * s);
                p.grip = v(0.52, 1.36, 0.30);
                p.shaft = v(0.52, 0.84, -0.05).normalize();
            }),
            [0.0, 0.0, 0.0, 0.005, 0.038, 0.100, -0.144, 0.088, -0.268, -0.117, -0.344, -0.146],
            [0.0; 13],
        )
    };
    // Heels in the grass, weight behind them.
    let skid = super::style_b::eased(
        base.with(|p| {
            p.root = v(-0.12, 0.0, -0.10);
            p.root_yaw = 10.0;
            p.hips = v(0.0, -0.17, -0.20);
            p.hip.y = 8.0;
            p.chest = v(0.0, 14.0, 0.0);
            p.feet = [
                Foot { at: v(0.18, 0.0, 0.24), yaw: 8.0, heel: -14.0 },
                Foot { at: v(-0.18, 0.0, 0.20), yaw: -8.0, heel: -14.0 },
            ];
            p.hands[1] = arm(0.50, 1.30, 0.10);
            p.grip = v(0.52, 1.42, 0.30);
            p.shaft = v(0.45, 0.88, -0.05).normalize();
        }),
        [0.001, -0.012, 0.007, 0.018, -0.051, 0.022, -0.275, -0.766, 0.029, -0.080, 0.178, 0.271],
        [0.0; 13],
    );
    let leap = super::style_b::eased(
        base.with(|p| {
            p.root = v(0.0, 0.23, 0.0);
            p.hips = v(0.0, -0.04, 0.0);
            p.chest = v(-8.0, -9.0, 3.0);
            p.feet = [
                Foot { at: v(0.20, 0.10, -0.12), yaw: 14.0, heel: 50.0 },
                Foot { at: v(-0.20, 0.14, -0.16), yaw: -14.0, heel: 56.0 },
            ];
            p.hands[1] = arm(0.44, 1.72, 0.12);
            p.grip = v(0.44, 1.76, 0.26);
            p.shaft = v(0.30, 0.94, 0.05).normalize();
            p.look = v(0.10, -0.05, 1.0);
            p.face = face(&[(LAUGH, 1.0), (JAW, 1.0), (ANGRY, 0.3)]);
        }),
        [0.007, -0.011, 0.017, 0.184, 0.062, 0.145, 0.134, -0.158, -0.086, 0.124, 0.659, -0.626],
        [0.0; 13],
    );
    let over = super::style_b::eased(
        leap.with(|p| {
            p.root.y = 0.12;
            p.chest.y = 14.0;
            p.grip = v(0.46, 1.36, 0.56);
            p.shaft = v(0.18, 0.20, 0.96).normalize();
            p.feet = [
                Foot { at: v(0.24, 0.05, 0.08), yaw: 20.0, heel: 20.0 },
                Foot { at: v(-0.24, 0.05, 0.04), yaw: -20.0, heel: 20.0 },
            ];
        }),
        [-0.001, 0.023, -0.011, 0.0, 0.0, 0.0, 0.050, 0.090, -0.200, 0.216, 0.084, -0.200],
        [0.0; 13],
    );
    let hop = |p: &mut Pose, up: f32| hat(p, smooth(up * 5.0), v(0.0, 1.80 + 0.27 * up, 0.08), v(20.0 * up, -10.0 * up, 0.0));
    let land = super::style_b::eased(
        lean().with(|p| {
            p.hips = v(0.04, -0.24, -0.10);
            p.hip.y = 16.0;
            p.chest = v(8.0, 30.0, 4.0);
            ground(p, v(0.50, 1.00, 0.40), v(-0.04, -1.0, 0.03));
            p.feet =
                [Foot { at: v(0.27, 0.0, 0.10), yaw: 26.0, heel: 0.0 }, Foot { at: v(-0.27, 0.0, 0.08), yaw: -26.0, heel: 0.0 }];
            p.hands[1] = arm(0.52, 1.02, 0.02);
            p.look = v(0.12, -0.10, 1.0);
            p.face = face(&[(ANGRY, 0.7), (JAW, 0.7)]);
        }),
        [0.040, 0.012, 0.024, -0.082, 0.024, 0.201, 0.115, -0.119, -0.186, 0.098, -0.070, 0.381],
        [0.0; 13],
    );
    let proud = super::style_b::eased(
        lean().with(|p| {
            p.hands[1] = hip_hand(1);
            p.chest = v(-6.0, -8.0, 4.0);
            p.look = v(0.0, 0.10, 1.0);
            p.face = face(&[(SMILE, 1.0), (BROWS, 0.5), (0, 0.9)]);
        }),
        [0.001, -0.006, 0.0, 0.047, 0.005, 0.034, -0.038, 0.188, 0.054, 0.241, 0.160, 0.011],
        [-0.010, -0.005, 0.004, 0.015, 0.029, -0.062, -0.036, 0.069, -0.007, 0.160, -0.077, 0.004, 0.014],
    );
    let mut p = play(
        &[
            (0.0, run(1.0, -0.42, -0.44)),
            (0.18, run(-1.0, -0.28, -0.26)),
            (0.36, skid),
            (0.50, skid),
            (0.72, leap),
            (0.86, over),
            (0.98, land),
            (1.16, land),
            (1.55, proud),
            (9.0, proud),
        ],
        t,
    );
    let u = ((t - 0.96) / 0.50).clamp(0.0, 1.0);
    hop(&mut p, 4.0 * u * (1.0 - u));
    p
}

pub fn portrait(style: SwingStyle) -> Option<[f32; 11]> {
    match style {
        SwingStyle::Flow => Some(face(&[(SMIRK, 0.6), (SMILE, 0.25), (BROWS, 0.15)])),
        SwingStyle::Axe => Some(face(&[(SMILE, 0.9), (LAUGH, 0.2), (BROWS, 0.3)])),
        _ => None,
    }
}

/// Seconds to stay with them after a shot.
pub fn stay(style: SwingStyle, f: Feeling) -> f32 {
    match (style, f) {
        (SwingStyle::Flow, Feeling::Thrilled) => 5.4,
        (SwingStyle::Flow, Feeling::Furious) => 5.0,
        (SwingStyle::Axe, Feeling::Furious) => 6.4,
        (SwingStyle::Axe, Feeling::Thrilled) => 4.2,
        (SwingStyle::Flow | SwingStyle::Axe, Feeling::Pleased | Feeling::Cross) => 3.2,
        _ => 0.0,
    }
}

pub fn feel(style: SwingStyle, f: Feeling, t: f32, n: u32) -> Option<Pose> {
    Some(match (style, f) {
        (SwingStyle::Flow, Feeling::Record) => long_pour(t),
        (SwingStyle::Flow, Feeling::Thrilled) => tea(t),
        (SwingStyle::Flow, Feeling::Pleased) => tip(t),
        (SwingStyle::Flow, Feeling::Calm) => bow(t),
        (SwingStyle::Flow, Feeling::Cross) => empty(t),
        (SwingStyle::Flow, Feeling::Furious) => breath(t),
        (SwingStyle::Axe, Feeling::Record) => shear(t, false),
        (SwingStyle::Axe, Feeling::Thrilled) => belly(t),
        (SwingStyle::Axe, Feeling::Pleased) if n % 2 == 1 => toss(t, 1.0),
        (SwingStyle::Axe, Feeling::Pleased) => smarten(t),
        (SwingStyle::Axe, Feeling::Calm) => scratch(t),
        (SwingStyle::Axe, Feeling::Cross) => slap_thigh(t),
        (SwingStyle::Axe, Feeling::Furious) => stamp(t),
        _ => return None,
    })
}

// The tea grower.

/// A cup in the left hand.
fn cup(at: Vec3) -> Hand {
    Hand { at, palm: v(-1.0, 0.0, 0.0), fingers: v(-0.15, 0.0, 1.0), curl: 0.62, elbow: v(0.3, -0.2, 0.0), ..default() }
}

/// The pot in the right hand. `tilt` 0 upright, 1 pours.
fn pot(at: Vec3, tilt: f32) -> Hand {
    let a = tilt * 0.95;
    Hand {
        at,
        palm: v(1.0, 0.0, 0.1),
        // It pours towards the own left.
        fingers: v(0.80 * a.cos(), -a.sin(), 0.60 * a.cos()),
        curl: 0.80,
        elbow: v(-0.6, 0.35 * tilt, 0.0),
        ..default()
    }
}

fn with_tea() -> Pose {
    eased(
        free().with(|p| {
            p.hands[0] = cup(v(0.10, 1.10, 0.36));
            p.hands[0].elbow = v(0.75, -0.2, 0.0);
            p.hands[1] = pot(v(-0.24, 1.12, 0.26), 0.0);
            p.own.holds = [[0.0, 1.0], [1.0, 0.0]];
            p.look = v(0.10, -0.40, 1.0);
            p.face = face(&[(SMIRK, 0.6), (SMILE, 0.3)]);
        }),
        [0.0, 0.0, 0.0, -0.020, 0.011, 0.018, 0.0, 0.0, 0.0, 0.133, -0.089, 0.163],
        [0.002, 0.0, 0.0, -0.027, -0.003, -0.002, 0.027, -0.001, 0.016, -0.029, -0.043, -0.048, 0.011],
    )
}

/// Pours herself a cup, smells it, drinks it, and lifts what is left to the crowd.
fn tea(t: f32) -> Pose {
    let ready = with_tea();
    let pour = eased(
        ready.with(|p| {
            p.hands[1] = pot(v(-0.17, 1.30, 0.32), 1.0);
            p.own.tea = v(0.075, 1.235, 0.44);
            p.own.falls = 0.10;
        }),
        [0.003, 0.004, 0.011, -0.059, 0.067, -0.043, -0.076, -0.021, 0.087, 0.034, -0.030, -0.004],
        [0.001, -0.002, 0.002, 0.011, -0.002, -0.009, 0.006, -0.014, 0.001, -0.009, 0.014, -0.015, -0.002],
    );
    let sip = eased(
        ready.with(|p| {
            p.hands[0] = cup(v(0.045, 1.475, 0.215));
            p.hands[0].fingers = v(-0.55, 0.12, 0.45);
            p.hands[1].at = v(-0.27, 1.04, 0.22);
            p.look = v(0.0, -0.05, 1.0);
            p.face = face(&[(0, 1.0), (1, 1.0), (SMIRK, 0.3)]);
        }),
        [-0.003, 0.001, 0.001, -0.028, 0.011, -0.007, -0.278, 0.377, 0.190, 0.557, -0.178, 0.209],
        [0.0, -0.003, -0.001, 0.0, 0.0, 0.0, -0.003, 0.006, 0.004, -0.034, 0.067, -0.072, -0.003],
    );
    let tilt = sip.with(|p| {
        p.chest.y -= 7.0;
        p.look.y = 0.22;
        p.hands[0].at += v(0.0, 0.035, -0.005);
    });
    let cheers = eased(
        ready.with(|p| {
            p.hands[0] = cup(v(0.33, 1.60, 0.36));
            p.look = v(0.05, 0.04, 1.0);
            p.chest.y -= 3.0;
            p.face = face(&[(SMILE, 0.9), (SMIRK, 0.3)]);
        }),
        [0.0, 0.0, 0.0, -0.002, 0.004, 0.002, 0.001, 0.0, 0.0, -0.024, 0.016, 0.021],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.003],
    );
    let dry = |p: Pose| p.with(|p| p.own.tea = pour.own.tea);
    play(
        &[
            (0.0, beside()),
            (0.40, dry(ready)),
            (0.80, pour),
            (1.75, pour),
            (2.05, dry(ready)),
            (2.55, sip),
            (2.85, tilt),
            (3.35, tilt),
            (3.70, ready),
            (4.10, cheers),
            (4.75, cheers),
            (5.4, ready),
            (9.0, ready),
        ],
        t,
    )
}

/// From as high as she can reach, without looking, and not a drop beside the cup.
fn long_pour(t: f32) -> Pose {
    let ready = with_tea();
    let high = |h: f32, look: Vec3| {
        eased(
            ready.with(|p| {
                p.hands[0] = cup(v(0.10 - 0.03 * h, 1.10 - 0.16 * h, 0.36 + 0.10 * h));
                p.hands[0].elbow = v(0.75, -0.2, 0.0);
                p.hands[1] = pot(v(-0.17 - 0.03 * h, 1.30 + 0.50 * h, 0.34 + 0.08 * h), 1.0);
                p.hands[1].elbow = v(-0.8, 0.2, 0.0);
                p.own.tea = v(0.075 - 0.03 * h, 1.235 + 0.50 * h, 0.44 + 0.08 * h);
                p.own.falls = 0.10 + 0.68 * h;
                p.look = look;
                p.chest = v(-6.0 * h, 2.0 - 7.0 * h, 5.0 * h);
                p.hips.y = 0.012 * h;
            }),
            [0.001, 0.001, -0.001, 0.004, -0.010, -0.001, 0.009, -0.010, 0.005, 0.200, 0.045, 0.121],
            [0.0; 13],
        )
    };
    let away = high(1.0, v(-0.45, 0.10, 0.95)).with(|p| {
        p.tilt = 7.0;
        p.face = face(&[(SMIRK, 1.0), (BROWS, 0.9)]);
    });
    let up = eased(
        ready.with(|p| {
            // One turn of the wrist: the cup is empty.
            p.hands[0] = cup(v(0.42, 1.74, 0.26));
            p.hands[1] = pot(v(-0.40, 1.44, 0.20), 0.0);
            p.look = v(0.0, 0.18, 1.0);
            p.chest = v(0.0, -7.0, 0.0);
            p.hips.y = 0.015;
            p.feet[0].heel = 14.0;
            p.feet[1].heel = 14.0;
            p.face = face(&[(LAUGH, 0.9), (SMILE, 0.4)]);
        }),
        [0.0, -0.001, -0.001, 0.008, -0.007, 0.005, -0.012, 0.013, -0.013, -0.007, -0.008, 0.009],
        [0.001, 0.0, -0.001, 0.005, -0.002, -0.007, 0.002, 0.001, -0.005, 0.014, -0.004, -0.011, 0.0],
    );
    let drink = eased(
        ready.with(|p| {
            p.hands[0] = cup(v(0.045, 1.49, 0.215));
            p.hands[0].fingers = v(-0.55, 0.15, 0.45);
            p.look = v(0.0, 0.30, 1.0);
            p.chest.y = -9.0;
            p.face = face(&[(0, 1.0), (1, 1.0)]);
        }),
        [-0.001, 0.0, 0.0, -0.004, 0.0, 0.005, -0.011, 0.005, -0.004, 0.005, -0.005, -0.011],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.006, 0.0, -0.010, -0.001],
    );
    // Round in front of the chest on its way up.
    let lift = eased(
        drink.with(|p| {
            p.hands[0] = cup(v(0.20, 1.26, 0.42));
            p.hands[1] = pot(v(-0.27, 1.12, 0.28), 0.0);
            p.look = v(0.0, 0.0, 1.0);
            p.chest.y = -2.0;
        }),
        [0.0, 0.0, 0.0, 0.002, 0.007, -0.003, 0.0, 0.0, 0.0, -0.542, -0.112, -0.443],
        [0.0; 13],
    );
    let at = |p: Pose, q: &Pose| p.with(|p| p.own.tea = q.own.tea);
    let low = high(0.0, v(0.1, -0.35, 1.0));
    let end = low.with(|p| p.own.falls = 0.0);
    play(
        &[
            (0.0, beside()),
            (0.30, at(ready, &low)),
            (0.55, low),
            (1.10, high(1.0, v(0.05, -0.1, 1.0))),
            (1.35, away),
            (2.00, away),
            (2.35, low),
            (2.50, end),
            (2.68, lift),
            (2.86, drink),
            (3.20, drink),
            (3.55, up),
            (3.80, up.with(|p| p.hips.y -= 0.02)),
            (4.05, up),
            (6.0, up),
            (9.0, up),
        ],
        t,
    )
}

/// Two fingers to the brim, and the least smile there is.
fn tip(t: f32) -> Pose {
    let base = beside();
    let touch = eased(
        base.with(|p| {
            p.hands[1] = brim(1);
            p.hands[1].at = v(-0.175, 1.655, 0.25);
            p.look = v(0.0, -0.10, 1.0);
            p.tilt = -4.0;
            p.face = face(&[(SMIRK, 1.0), (SMILE, 0.2)]);
        }),
        [-0.001, 0.0, -0.001, 0.006, 0.0, -0.001, -0.013, -0.007, 0.010, 0.001, -0.006, -0.008],
        [-0.013, -0.039, 0.029, 0.011, -0.006, 0.019, 0.0, 0.0, -0.001, -0.061, -0.036, -0.021, -0.016],
    );
    let nod = touch.with(|p| {
        p.look = v(0.0, -0.34, 1.0);
        p.chest.y += 5.0;
        p.face = face(&[(SMIRK, 0.8), (0, 0.9), (1, 0.9)]);
    });
    play(&[(0.0, base), (0.45, touch), (0.75, nod), (1.05, nod), (1.35, touch), (1.80, touch), (2.4, base), (9.0, base)], t)
}

fn bow(t: f32) -> Pose {
    let base = beside();
    let down = base.with(|p| {
        p.look = v(0.0, -0.32, 1.0);
        p.chest.y += 7.0;
        p.face = face(&[(0, 0.8), (1, 0.8), (SMIRK, 0.4)]);
    });
    play(&[(0.0, base), (0.5, base), (1.0, down), (1.4, down), (2.0, base), (9.0, base)], t)
}

/// Turns the cup over. Nothing comes out. That is what the shot was worth.
fn empty(t: f32) -> Pose {
    let hold = eased(
        free().with(|p| {
            p.hands[0] = cup(v(0.14, 1.22, 0.38));
            p.own.holds = [[0.0, 0.0], [1.0, 0.0]];
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.04, 0.0, 0.0);
            p.look = v(0.12, -0.25, 1.0);
            p.face = face(&[(BROWS, 0.4)]);
        }),
        [-0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.002, -0.005, -0.002, -0.005, -0.004, -0.004],
        [-0.009, -0.007, -0.001, 0.006, 0.005, 0.004, 0.043, 0.085, -0.034, -0.002, -0.020, -0.006, 0.005],
    );
    let over = eased(
        hold.with(|p| {
            p.hands[0].at = v(0.20, 1.28, 0.42);
            p.hands[0].palm = v(0.75, 0.10, -0.55);
            p.hands[0].fingers = v(0.20, -0.15, 0.95);
            p.hands[0].elbow = v(0.9, 0.7, 0.0);
            p.look = v(0.18, -0.30, 1.0);
        }),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.002, 0.002, -0.002, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.001, 0.001, -0.002, 0.0, -0.001, -0.001, -0.008, 0.003, -0.017, -0.004],
    );
    let shake = |y: f32| over.with(|p| p.hands[0].at.y += y);
    let stare = over.with(|p| {
        p.look = v(-0.10, 0.02, 1.0);
        p.tilt = 5.0;
        p.face = face(&[(BROWS, 1.0), (FROWN, 0.35)]);
    });
    play(
        &[
            (0.0, beside()),
            (0.45, hold),
            (0.95, over),
            (1.15, shake(-0.05)),
            (1.30, shake(0.02)),
            (1.45, shake(-0.05)),
            (1.60, over),
            (2.0, stare),
            (3.0, stare),
            (3.6, hold),
            (9.0, hold),
        ],
        t,
    )
}

/// One breath, as long as it needs to be.
fn breath(t: f32) -> Pose {
    let palm = |k: f32, at: Vec3, up: f32| Hand {
        at: v(at.x * k, at.y, at.z),
        palm: v(0.0, up, 0.1),
        fingers: v(-0.85 * k, 0.0, 0.5),
        curl: 0.15,
        elbow: v(0.8 * k, 0.1, 0.0),
        ..default()
    };
    let arms = |at: Vec3, up: f32| free().with(|p| p.hands = [palm(1.0, at, up), palm(-1.0, at, up)]);
    let low = arms(v(0.13, 0.93, 0.28), 1.0);
    let half = arms(v(0.15, 1.24, 0.32), 1.0).with(|p| {
        p.hips.y = 0.008;
        p.chest.y = -4.0;
        p.look = v(0.0, 0.05, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (BROWS, 0.4)]);
    });
    let full = arms(v(0.24, 1.50, 0.26), 1.0).with(|p| {
        p.hips.y = 0.035;
        p.feet[0].heel = 26.0;
        p.feet[1].heel = 26.0;
        p.chest.y = -13.0;
        p.look = v(0.0, 0.20, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (BROWS, 0.9), (FROWN, 0.3)]);
    });
    // Still holding it.
    let held = full.with(|p| {
        p.hips.y = 0.045;
        p.chest.y = -15.0;
        p.face = face(&[(0, 0.0), (1, 1.0), (BROWS, 1.0), (FROWN, 0.4)]);
    });
    let out = arms(v(0.15, 1.16, 0.32), -1.0).with(|p| {
        p.hips.y = -0.05;
        p.chest.y = 12.0;
        p.look = v(0.0, -0.12, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (SURPRISE, 0.45), (JAW, 0.15)]);
    });
    let gone = arms(v(0.16, 0.86, 0.26), -1.0).with(|p| {
        p.hips.y = -0.17;
        p.chest.y = 27.0;
        p.look = v(0.0, -0.30, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (SURPRISE, 0.35)]);
    });
    let fine = beside().with(|p| p.face = face(&[(SMIRK, 0.5), (BROWS, 0.3)]));
    play(
        &[
            (0.0, beside()),
            (0.4, low),
            (1.1, half),
            (1.8, full),
            (2.3, held),
            (2.7, full),
            (3.4, out),
            (4.3, gone),
            (5.0, fine),
            (9.0, fine),
        ],
        t,
    )
}

/// Down on her heels to see how the green runs.
pub fn crouch(p: Pose, k: f32) -> Pose {
    let low = rest(0.0).with(|p| {
        p.root_yaw = 62.0;
        p.root.x = -0.45;
        p.hips = v(0.0, -0.50, -0.06);
        p.hip = v(0.0, 14.0, 0.0);
        p.chest = v(0.0, 24.0, 0.0);
        p.feet =
            [Foot { at: v(0.13, 0.0, 0.16), yaw: 20.0, heel: 8.0 }, Foot { at: v(-0.13, 0.0, 0.02), yaw: -18.0, heel: 40.0 }];
        ground(p, v(0.04, 0.84, 0.44), v(0.0, -1.0, 0.12));
        p.look = v(0.30, -0.12, 1.0);
        p.face = face(&[(SMIRK, 0.4)]);
    });
    p.mix(&low, k)
}

// The shearer.

/// A dash, a dive, and as far on his front as the grass allows.
fn belly(t: f32) -> Pose {
    let glad = face(&[(LAUGH, 1.0), (JAW, 0.7), (BROWS, 0.6)]);
    let drop = |p: &mut Pose| {
        // The club stays behind.
        p.stands = 0.0;
        p.grip = v(0.70, 0.05, -0.30 - p.root.z);
        p.shaft = v(0.75, -0.03, -0.66).normalize();
        p.hands[0].lock = 0.0;
    };
    let away = let_go(lean());
    let kick = (t * 8.0).sin();
    let run = |s: f32, z: f32| {
        stand().with(|p| {
            p.root.z = z;
            drop(p);
            p.hips = v(0.0, -0.06, 0.05);
            p.hip.y = 10.0;
            p.chest = v(16.0 * s, 24.0, 0.0);
            let (a, b) = if s > 0.0 { (0, 1) } else { (1, 0) };
            p.feet[a] = Foot { at: v(p.feet[a].at.x, 0.20, 0.38), yaw: 0.0, heel: 0.0 };
            p.feet[b] = Foot { at: v(p.feet[b].at.x, 0.03, -0.30), yaw: 0.0, heel: 50.0 };
            p.hands[a] = fist(v(p.hands[a].at.x, 1.00, -0.18), v(0.0, 0.0, 1.0));
            p.hands[b] = fist(v(p.hands[b].at.x, 1.16, 0.34), v(0.0, 0.8, 0.5));
            p.look = v(0.0, 0.0, 1.0);
            p.face = glad;
        })
    };
    let reach = |x: f32, y: f32, z: f32| {
        [1.0, -1.0].map(|k| Hand {
            at: v(x * k, y, z),
            palm: v(0.0, -1.0, 0.0),
            fingers: v(0.25 * k, 0.05, 1.0),
            curl: 0.05,
            elbow: v(0.8 * k, 0.2, 0.0),
            ..default()
        })
    };
    let fly = twin(stand().with(|p| {
        p.root.z = -0.05;
        drop(p);
        p.hips = v(0.0, -0.36, 0.0);
        p.hip = v(0.0, 66.0, 0.0);
        p.chest = v(0.0, 74.0, 0.0);
        p.feet =
            [Foot { at: v(0.14, 0.34, -0.72), yaw: 0.0, heel: 74.0 }, Foot { at: v(-0.14, 0.44, -0.70), yaw: 0.0, heel: 80.0 }];
        p.hands = reach(0.24, 0.80, 0.95);
        p.look = v(0.0, 0.15, 1.0);
        p.face = glad;
    }));
    let flat = |z: f32, yaw: f32, kick: f32| {
        fly.with(|p| {
            p.root.z = z;
            drop(p);
            p.root_yaw = yaw;
            p.hips = v(0.0, -0.815, 0.0);
            p.hip = v(0.0, 88.0, 0.0);
            p.chest = v(0.0, 74.0, 0.0);
            p.hands = reach(0.30, 0.07, 0.95);
            // Knees on the grass, one heel up and then the other.
            p.feet = [(0.15, kick), (-0.15, -kick)].map(|(x, k)| {
                let (s, c) = (0.95 + 0.62 * k).sin_cos();
                Foot { at: v(x, 0.13 + 0.40 * s, -0.42 - 0.40 * c), yaw: 0.0, heel: 100.0 + 50.0 * s }
            });
            p.look = v(0.0, 0.25, 1.0);
        })
    };
    // Chin in his hands, heels in the air.
    let proud = |kick: f32| {
        twin(super::style_b::eased(
            flat(0.50, 8.0, kick).with(|p| {
                p.chest.y = 50.0;
                p.hands = [1.0, -1.0].map(|k| Hand {
                    at: v(0.09 * k, 0.36, 0.60),
                    palm: v(-0.3 * k, 0.8, -0.3),
                    fingers: v(0.1 * k, 0.75, -0.5),
                    curl: 0.3,
                    elbow: v(0.5 * k, -0.6, 0.6),
                    ..default()
                });
                p.look = v(0.0, 0.12, 1.0);
                p.face = face(&[(SMILE, 1.0), (BROWS, 0.6)]);
            }),
            [0.0; 12],
            [-0.021, -0.005, -0.013, -0.080, -0.045, 0.170, 0.115, 0.117, -0.002, -0.137, -0.287, -0.562, 0.054],
        ))
    };
    play(
        &[
            (0.0, lean()),
            (0.16, away),
            (0.34, run(1.0, -0.25)),
            (0.52, run(-1.0, -0.22)),
            (0.78, fly),
            (0.98, flat(0.10, 2.0, 0.6)),
            (1.45, flat(0.44, 10.0, -0.4)),
            (1.85, flat(0.50, 8.0, 0.3)),
            (2.30, proud(kick)),
            (9.0, proud(kick)),
        ],
        t,
    )
}

/// The club tips over outwards.
fn let_go(from: Pose) -> Pose {
    from.with(|p| {
        p.hands[0].lock = 0.0;
        p.hands[0].at = v(0.44, 1.05, 0.26);
        p.stands = 0.0;
        p.grip = v(0.66, 0.92, 0.30);
        p.shaft = v(0.40, -0.72, -0.35).normalize();
    })
}

/// The left hand does what the right one does.
fn twin(p: Pose) -> Pose {
    p.with(|p| {
        let m = |a: Vec3| v(-a.x, a.y, a.z);
        let h = p.hands[1];
        p.hands[0] = Hand { at: m(h.at), palm: m(h.palm), fingers: m(h.fingers), elbow: m(h.elbow), ..h };
    })
}

/// Clips the club like a sheep: three long blows, and it may go.
/// `narrow` keeps the club in front of him, where there is little room.
fn shear(t: f32, narrow: bool) -> Pose {
    let glad = face(&[(SMILE, 0.8), (JAW, 0.2), (ANGRY, 0.2)]);
    let bent = super::style_b::eased(
        lean().with(|p| {
            // The club stands between his knees, held by the neck.
            p.hips = v(0.0, -0.22, -0.16);
            p.hip = v(0.0, 34.0, 0.0);
            p.chest = v(4.0, 58.0, 0.0);
            p.feet =
                [Foot { at: v(0.27, 0.0, 0.14), yaw: 24.0, heel: 0.0 }, Foot { at: v(-0.27, 0.0, 0.14), yaw: -24.0, heel: 0.0 }];
            ground(p, v(0.05, 1.03, 0.52), v(-0.02, -0.98, -0.06));
            p.look = v(0.0, -0.75, 0.65);
            p.face = glad;
        }),
        if narrow {
            [-0.001, 0.0, 0.0, -0.004, -0.015, -0.009, 0.005, 0.003, -0.004, -0.019, 0.031, -0.020]
        } else {
            [-0.006, -0.006, -0.001, 0.164, -0.250, -0.166, 0.153, 0.259, 0.079, -0.002, 0.072, -0.071]
        },
        [0.0; 13],
    );
    let blow = |y: f32| {
        super::style_b::eased(
            bent.with(|p| {
                p.hands[1] = Hand {
                    at: v(-0.05, y, 0.50),
                    palm: v(0.6, 0.0, -0.7),
                    fingers: v(0.55, 0.35, 0.35),
                    curl: 0.55,
                    elbow: v(-0.8, 0.4, 0.0),
                    ..default()
                };
                p.chest.x = -4.0 + 12.0 * (0.8 - y);
                p.chest.y = 62.0 - 14.0 * y;
            }),
            if narrow {
                [0.0, 0.0, 0.0, -0.351, -0.200, -0.023, 0.007, -0.003, 0.010, 0.002, 0.006, -0.006]
            } else {
                [-0.012, -0.006, 0.001, -0.625, -0.397, -0.174, 0.001, -0.085, -0.073, -0.021, 0.025, -0.018]
            },
            if narrow { [0.0, 0.0, 0.0, 0.0, 0.001, -0.001, -0.013, 0.002, -0.003, 0.0, -0.005, 0.002, 0.0] } else { [0.0; 13] },
        )
    };
    let slap = super::style_b::eased(
        blow(0.55).with(|p| {
            p.hands[1].at = v(-0.20, 0.62, 0.36);
            p.face = face(&[(LAUGH, 0.8), (JAW, 0.5)]);
        }),
        if narrow {
            [0.0, 0.0, -0.001, -0.001, 0.001, 0.001, 0.009, -0.007, -0.022, -0.001, 0.006, 0.004]
        } else {
            [0.0, 0.0, 0.0, -0.138, 0.085, 0.093, -0.001, 0.037, -0.057, -0.007, 0.011, -0.014]
        },
        [0.0; 13],
    );
    // Off it goes: both arms up, the hat in the hand.
    let up = |s: f32| {
        super::style_b::eased(
            lean().with(|p| {
                p.stands = 0.0;
                p.grip = v(0.52, 1.60, 0.14);
                p.shaft = v(0.22, 0.97, 0.0).normalize();
                if narrow {
                    p.grip = v(0.46, 1.50, 0.20);
                    p.shaft = v(0.12, 0.98, 0.14).normalize();
                }
                // Held by the brim.
                let at = v(-0.44 + 0.08 * s, 1.84, 0.14);
                p.hands[1] = Hand { at, palm: v(0.2, -0.3, 0.9), fingers: v(-0.4, 0.9, 0.0), curl: 0.75, ..default() };
                hat(p, 1.0, at + v(-0.13 + 0.05 * s, 0.11, 0.02), v(0.0, 0.0, -24.0 + 26.0 * s));
                p.chest = v(6.0 * s, -10.0, 4.0 * s);
                p.hips = v(0.03 * s, -0.04, 0.03);
                p.look = v(0.0, 0.25, 1.0);
                p.face = face(&[(LAUGH, 1.0), (JAW, 0.8), (BROWS, 0.6)]);
            }),
            if narrow {
                [0.001, -0.002, 0.004, 0.114, -0.121, -0.188, -0.225, 0.015, -0.056, -0.030, -0.189, -0.031]
            } else {
                [-0.006, -0.003, -0.002, 0.0, 0.0, 0.0, -0.066, -0.009, -0.093, -0.028, -0.141, -0.014]
            },
            if narrow {
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.012, 0.014, -0.032, -0.110, 0.088, 0.090, 0.0]
            } else {
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.012, 0.014, -0.032, -0.041, 0.038, 0.086, 0.0]
            },
        )
    };
    let grab = super::style_b::eased(
        lean().with(|p| {
            p.grip = v(0.58, 1.25, 0.36);
            p.shaft = v(0.90, 0.10, 0.35).normalize();
            if narrow {
                p.grip = v(0.44, 1.22, 0.42);
                p.shaft = v(0.14, 0.10, 0.98).normalize();
            }
            p.stands = 0.0;
            p.hands[1] = brim(1);
            hat(p, 0.0, v(-0.10, 1.95, 0.08), Vec3::ZERO);
        }),
        if narrow {
            [-0.004, 0.014, 0.023, -0.240, 0.319, -0.141, -0.431, -0.525, -0.053, 0.185, 0.364, 0.086]
        } else {
            [0.004, 0.007, 0.005, -0.078, 0.060, 0.104, -0.347, -0.588, -0.287, 0.252, 0.252, -0.066]
        },
        if narrow {
            [0.003, 0.001, 0.003, 0.050, 0.031, 0.041, 0.013, -0.011, 0.012, 0.175, -0.059, 0.018, 0.0]
        } else {
            [0.003, 0.001, 0.003, -0.007, 0.025, 0.016, 0.027, 0.021, -0.014, 0.192, -0.071, -0.029, 0.0]
        },
    );
    // Round the outside, never through him.
    let out = |k: f32| {
        super::style_b::eased(
            lean().mix(&bent, k).with(|p| {
                ground(p, v(0.50 - 0.28 * k, 1.0, 0.44 + 0.12 * k), v(0.02, -1.0, 0.08));
            }),
            if narrow {
                [-0.001, 0.0, 0.002, -0.040, 0.005, -0.095, 0.009, -0.003, 0.005, 0.482, 0.547, 0.499]
            } else {
                [0.002, -0.002, -0.002, -0.048, -0.008, 0.016, 0.073, -0.018, 0.072, 0.291, 0.188, 0.020]
            },
            [0.0; 13],
        )
    };
    let mut keys = vec![(0.0, lean()), (0.14, out(0.2)), (0.26, out(0.8)), (0.40, blow(0.84))];
    for i in 0..3 {
        let at = 0.40 + i as f32 * 0.50;
        keys.extend([(at + 0.34, blow(0.34)), (at + 0.50, blow(0.84))]);
    }
    keys.extend([(2.05, slap), (2.24, out(0.8)), (2.42, out(0.2)), (2.62, grab)]);
    for i in 0..5 {
        keys.push((2.88 + i as f32 * 0.32, up(if i % 2 == 0 { 1.0 } else { -1.0 })));
    }
    if narrow {
        keys.truncate(keys.len() - 2);
        keys.extend([(3.86, grab), (4.20, lean()), (9.0, lean())]);
    } else {
        keys.push((9.0, up(1.0)));
    }
    play(&keys, t)
}

/// The hat goes up, turns over, and comes down where it belongs.
/// `up` is how high: less where there is no sky.
fn toss(t: f32, up: f32) -> Pose {
    let base = lean().with(|p| p.face = face(&[(SMILE, 1.0)]));
    let grab = super::style_b::eased(
        base.with(|p| {
            p.hands[1] = brim(1);
            p.look = v(0.0, 0.0, 1.0);
            hat(p, 0.0, v(-0.05, 1.95, 0.10), Vec3::ZERO);
        }),
        [0.0, 0.0, 0.0, -0.032, -0.050, -0.017, -0.021, -0.009, -0.004, 0.022, -0.019, -0.001],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.016],
    );
    let throw = super::style_b::eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.22, 1.72 + 0.26 * up, 0.20),
                palm: v(0.3, 0.6, 0.3),
                fingers: v(0.2, 0.9, 0.1),
                curl: 0.2,
                ..default()
            };
            p.look = v(0.0, 0.75, 0.75);
            p.chest.y = -9.0;
        }),
        [0.0, 0.0, 0.0, -0.067, -0.022, 0.070, -0.081, 0.088, 0.140, 0.006, -0.001, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.001, 0.001, -0.002, 0.0, 0.0, 0.0, 0.0],
    );
    let (go, back) = (0.80, 1.75);
    let end = grab.with(|p| {
        p.hips.y -= 0.05;
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.6)]);
    });
    let mut p = play(
        &[
            (0.0, base),
            (0.40, grab),
            (0.55, grab),
            (go, throw),
            (1.55, throw),
            (back, end),
            (2.3, grab),
            (2.9, base),
            (9.0, base),
        ],
        t,
    );
    let u = ((t - 0.58) / (back - 0.58)).clamp(0.0, 1.0);
    let high = 4.0 * u * (1.0 - u);
    let k = smooth(high * 5.0);
    hat(&mut p, k, v(-0.02, 1.80 + 0.62 * up * high, 0.06), v(0.0, -360.0 * u, 0.0));
    p
}

/// Both ends of the moustache, then a flick of what hangs behind.
fn smarten(t: f32) -> Pose {
    let base = lean();
    let at = |x: f32| {
        super::style_b::eased(
            base.with(|p| {
                p.hands[1] = Hand {
                    at: v(-0.075 + 0.10 * x, 1.445, 0.225),
                    palm: v(0.35, 0.0, -0.9),
                    fingers: v(0.65, 0.6, -0.2),
                    curl: 0.55,
                    elbow: v(-0.7, 0.0, 0.0),
                    ..default()
                };
                p.look = v(0.05, 0.03, 1.0);
                p.face = face(&[(SMIRK, 0.8), (BROWS, 0.4)]);
            }),
            [0.0; 12],
            [0.0, -0.001, 0.002, 0.004, -0.032, -0.023, 0.038, 0.040, 0.006, -0.035, 0.028, 0.052, -0.079],
        )
    };
    let back = super::style_b::eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.20, 1.47, -0.10),
                palm: v(0.8, 0.0, 0.3),
                fingers: v(0.4, 0.5, -0.7),
                curl: 0.2,
                elbow: v(-0.9, 0.6, 0.2),
                ..default()
            };
            p.look = v(0.50, 0.05, 0.9);
            p.chest.x = 12.0;
        }),
        [0.0; 12],
        [-0.009, -0.014, 0.011, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.040, -0.040, 0.101, 0.001],
    );
    let flick = super::style_b::eased(
        back.with(|p| {
            p.hands[1].at = v(-0.44, 1.50, -0.18);
            p.hands[1].fingers = v(-0.8, 0.4, -0.4);
            p.look = v(-0.45, 0.16, 0.9);
            p.chest.x = -16.0;
            p.tilt = -8.0;
            p.face = face(&[(SMILE, 1.0), (0, 1.0)]);
        }),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.178, 0.192, -0.178, 0.0, 0.0, 0.0],
        [0.017, -0.060, 0.074, 0.0, 0.0, 0.0, 0.036, -0.038, 0.002, -0.086, -0.142, -0.122, 0.021],
    );
    play(
        &[
            (0.0, base),
            (0.35, at(0.8)),
            (0.60, at(-0.6)),
            (0.80, at(-0.9)),
            (1.15, back),
            (1.35, back),
            (1.60, flick),
            (2.1, flick),
            (2.7, base),
            (9.0, base),
        ],
        t,
    )
}

fn scratch(t: f32) -> Pose {
    let base = lean().with(|p| p.face = face(&[(SMIRK, 0.6)]));
    let at = |y: f32| {
        super::style_b::eased(
            base.with(|p| {
                p.hands[1] = Hand {
                    at: v(-0.05, 1.08 + y, 0.17),
                    palm: v(0.1, 0.0, -1.0),
                    fingers: v(0.85, -0.3, 0.0),
                    curl: 0.45,
                    elbow: v(-0.8, 0.1, 0.0),
                    ..default()
                };
                p.look = v(0.15, 0.02, 1.0);
                p.hips.z = 0.04;
                p.chest.y = -7.0;
            }),
            [-0.007, -0.007, -0.003, -0.145, 0.085, 0.060, 0.056, 0.003, -0.235, 0.062, 0.114, -0.101],
            [-0.059, 0.036, 0.044, 0.199, 0.024, 0.012, -0.265, -0.064, -0.587, 1.198, -0.297, -0.049, -0.039],
        )
    };
    let mut keys = vec![(0.0, base), (0.4, at(0.0))];
    for i in 0..6 {
        keys.push((0.55 + 0.13 * i as f32, at(if i % 2 == 0 { 0.035 } else { -0.035 })));
    }
    keys.extend([(1.8, base), (9.0, base)]);
    play(&keys, t)
}

/// The hat against the leg. It is not the hat's fault, and both know it.
fn slap_thigh(t: f32) -> Pose {
    let base = lean();
    let grab = super::style_b::eased(
        base.with(|p| {
            p.hands[1] = brim(1);
            hat(p, 0.0, v(-0.24, 1.62, 0.26), v(0.0, 40.0, 0.0));
            p.face = face(&[(ANGRY, 0.6), (FROWN, 0.5)]);
        }),
        [0.0; 12],
        [0.004, -0.002, 0.001, -0.005, -0.003, -0.009, 0.006, -0.010, 0.001, 0.002, 0.009, -0.010, 0.0],
    );
    let held = |at: Vec3, hit: f32| {
        base.with(|p| {
            p.hands[1] = Hand { at, palm: v(0.9, 0.0, 0.0), fingers: v(0.0, -0.9, 0.35), curl: 0.8, ..default() };
            hat(p, 1.0, at + v(0.02, -0.15, 0.06), v(0.0, 95.0, 90.0));
            p.own.hat.flat = 0.35 * hit;
            p.chest = v(-8.0 * hit, 8.0 + 8.0 * hit, 0.0);
            p.look = v(0.1, -0.25, 1.0);
            p.face = face(&[(ANGRY, 0.9), (JAW, 0.3 + 0.4 * hit), (FROWN, 0.4)]);
        })
    };
    let (up, down) = (
        super::style_b::eased(
            held(v(-0.46, 1.16, 0.20), 0.0),
            [0.0; 12],
            [0.044, 0.002, 0.030, -0.057, 0.001, -0.099, -0.117, 0.358, 0.280, -0.104, -0.012, -0.251, 0.041],
        ),
        super::style_b::eased(
            held(v(-0.25, 0.86, 0.10), 1.0),
            [0.0; 12],
            [0.0, 0.0, 0.0, 0.002, 0.0, 0.003, -0.010, 0.015, 0.012, 0.012, 0.034, -0.008, -0.114],
        ),
    );
    let done = base.with(|p| p.face = face(&[(FROWN, 0.5), (SAD, 0.3)]));
    play(
        &[
            (0.0, base),
            (0.35, grab),
            (0.65, up),
            (0.82, down),
            (1.05, up),
            (1.22, down),
            (1.45, up),
            (1.62, down),
            (2.0, down.with(|p| p.look = v(0.4, 0.3, 0.9))),
            (2.6, grab.with(|p| p.face = face(&[(FROWN, 0.5)]))),
            (3.1, done),
            (9.0, done),
        ],
        t,
    )
}

/// The hat goes down, he goes up and down on it, and then he sees what he has done.
fn stamp(t: f32) -> Pose {
    let cross = face(&[(ANGRY, 1.0), (JAW, 0.8)]);
    let spot = v(0.0, 0.055, 0.42);
    let base = lean().with(|p| {
        // The club is let go first.
        p.hands[0] = stand().hands[0];
        p.stands = 0.0;
        p.grip = v(0.70, 0.04, 0.35);
        p.shaft = v(0.55, -0.03, -0.83).normalize();
        p.face = cross;
    });
    let drop = let_go(lean()).with(|p| p.face = cross);
    let grab = twin(base.with(|p| {
        p.hands = [brim(0), brim(1)];
        hat(p, 0.0, v(0.0, 1.95, 0.10), Vec3::ZERO);
    }));
    let high = twin(base.with(|p| {
        for s in 0..2 {
            p.hands[s] = brim(s);
            p.hands[s].at += v(0.0, 0.32, 0.0);
        }
        hat(p, 1.0, v(0.0, 2.10, 0.20), Vec3::ZERO);
        p.chest.y = -10.0;
        p.look = v(0.0, 0.1, 1.0);
    }));
    let down = twin(base.with(|p| {
        p.hips = v(0.0, -0.20, -0.16);
        p.hip.y = 26.0;
        p.chest.y = 48.0;
        for (s, k) in [(0, 1.0), (1, -1.0)] {
            p.hands[s] =
                Hand { at: v(0.20 * k, 0.56, 0.62), palm: v(0.0, -1.0, 0.0), fingers: v(0.0, -0.5, 0.8), curl: 0.2, ..default() };
        }
        hat(p, 1.0, spot, v(12.0, 0.0, 0.0));
        p.look = v(0.0, -0.6, 0.8);
    }));
    // `up` in the air above it, or both boots on it.
    let jump = |up: f32, flat: f32| {
        twin(base.with(|p| {
            p.root = v(0.0, 0.34 * up + 0.05 * (1.0 - flat), 0.34);
            p.hips = v(0.0, -0.10 - 0.05 * (1.0 - up), 0.0);
            p.chest = v(0.0, 18.0, 0.0);
            p.hip.y = 6.0;
            for (s, k) in [(0, 1.0), (1, -1.0)] {
                p.feet[s] = Foot { at: v(0.10 * k, 0.14 * up, 0.10), yaw: 10.0 * k, heel: 8.0 * up };
                p.hands[s] = fist(v(0.42 * k, 1.05 + 0.34 * up, 0.22), v(0.0, 0.5, 0.7));
            }
            hat(p, 1.0, spot + v(0.0, -0.035 * flat, 0.0), v(12.0 + 40.0 * flat, 0.0, 0.0));
            p.own.hat.flat = flat;
            // They stay on the grass while he goes up.
            p.own.hat.at -= p.root;
            p.grip -= p.root;
            p.look = v(0.0, -0.8, 0.6);
            p.face = cross;
        }))
    };
    let stare = twin(super::style_b::eased(
        jump(0.0, 1.0).with(|p| {
            p.root.z = 0.02;
            p.grip = base.grip;
            p.own.hat.at = spot - v(0.0, 0.035, 0.0);
            p.chest.y = 24.0;
            p.hands = [1.0, -1.0].map(|k| Hand {
                at: v(0.14 * k, 1.42, 0.20),
                palm: v(-0.8 * k, 0.0, -0.5),
                fingers: v(-0.2 * k, 0.95, -0.1),
                curl: 0.2,
                elbow: v(0.8 * k, 0.3, 0.2),
                ..default()
            });
            p.face = face(&[(SURPRISE, 0.8), (SAD, 0.7), (BROWS, 0.8)]);
        }),
        [0.0; 12],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.021],
    ));
    let sorry = face(&[(SAD, 1.0), (JAW, 0.25), (BROWS, 0.5)]);
    let kneel = twin(super::style_b::eased(
        base.with(|p| {
            p.hips = v(0.0, -0.46, -0.04);
            p.hip.y = 14.0;
            p.chest.y = 40.0;
            p.feet =
                [Foot { at: v(0.30, 0.0, 0.24), yaw: 22.0, heel: 0.0 }, Foot { at: v(-0.18, 0.03, -0.34), yaw: 0.0, heel: 74.0 }];
            for (s, k) in [(0, 1.0), (1, -1.0)] {
                p.hands[s] = Hand {
                    at: v(0.20 * k, 0.14, 0.50),
                    palm: v(-0.8 * k, 0.4, 0.0),
                    fingers: v(0.0, -0.3, 0.9),
                    curl: 0.3,
                    ..default()
                };
            }
            hat(p, 1.0, spot, v(12.0, 0.0, 0.0));
            p.own.hat.flat = 0.95;
            p.look = v(0.0, -0.75, 0.7);
            p.face = sorry;
        }),
        [0.0; 12],
        [-0.027, 0.021, 0.102, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.081],
    ));
    // Held to the chest, punched back into shape and stroked.
    let hold = |stroke: f32, flat: f32| {
        base.with(|p| {
            p.hands[0] = Hand {
                at: v(0.17, 1.16, 0.32),
                palm: v(-0.9, 0.3, 0.0),
                fingers: v(-0.3, 0.1, 0.9),
                curl: 0.35,
                elbow: v(0.5, -0.2, 0.0),
                ..default()
            };
            p.hands[1] = Hand {
                at: v(-0.12 + 0.10 * stroke, 1.33, 0.30 + 0.05 * stroke),
                palm: v(0.35, -0.9, 0.0),
                fingers: v(0.7, 0.0, 0.7),
                curl: 0.15,
                elbow: v(-0.7, 0.2, 0.0),
                ..default()
            };
            hat(p, 1.0, v(0.0, 1.20, 0.34), v(0.0, -14.0, 0.0));
            p.own.hat.flat = flat;
            p.chest.y = 10.0;
            p.look = v(0.0, -0.55, 0.85);
            p.tilt = 9.0;
            p.face = sorry;
            p.face[JAW] = 0.25 + 0.35 * stroke.abs();
        })
    };
    let on = grab.with(|p| {
        p.hat_from(v(0.0, 1.85, 0.12));
        p.face = face(&[(SMILE, 0.6), (SAD, 0.3)]);
    });
    let end = base.with(|p| p.face = face(&[(SMILE, 0.5), (SAD, 0.3)]));
    play(
        &[
            (0.0, lean()),
            (0.16, drop),
            (0.34, grab),
            (0.52, high),
            (0.69, down),
            (0.95, jump(1.0, 0.0)),
            (1.12, jump(0.0, 0.9)),
            (1.35, jump(1.0, 0.85)),
            (1.52, jump(0.0, 1.0)),
            (1.75, jump(1.0, 0.95)),
            (1.92, jump(0.0, 1.0)),
            (2.35, stare),
            (2.95, stare),
            (3.45, kneel),
            (3.95, hold(-1.0, 0.8)),
            (4.13, hold(0.5, 0.15)),
            (4.40, hold(-1.0, 0.0)),
            (4.67, hold(1.0, 0.0)),
            (4.94, hold(-1.0, 0.0)),
            (5.20, hold(1.0, 0.0)),
            (5.42, on),
            (5.72, end),
            (9.0, end),
        ],
        t,
    )
}

impl Pose {
    /// The hat is on the head, but came from `at`.
    fn hat_from(&mut self, at: Vec3) {
        hat(self, 0.0, at, Vec3::ZERO);
    }
}

/// Spits in his hands and rubs them.
pub fn rub(t: f32) -> Pose {
    let palms = |x: f32, y: f32| {
        super::style_b::eased(
            lean().with(|p| {
                // The axe stands in the block meanwhile.
                ground(p, v(0.56, 1.00, 0.40), v(-0.10, -1.0, 0.16));
                for (s, k) in [(0, 1.0), (1, -1.0)] {
                    p.hands[s] = Hand {
                        at: v(0.030 * k, y + x * k, 0.36),
                        palm: v(-k, 0.0, 0.0),
                        fingers: v(0.0, 0.55, 0.85),
                        curl: 0.12,
                        elbow: v(0.5 * k, 0.0, 0.0),
                        ..default()
                    };
                }
                p.look = v(0.0, -0.40, 1.0);
            }),
            [-0.003, 0.003, 0.031, 0.072, 0.874, -0.669, 0.883, 0.481, -0.020, 0.272, 0.125, 0.539],
            [0.0, -0.004, -0.004, -0.003, 0.033, -0.074, -0.005, 0.024, 0.066, 0.219, -0.060, 0.052, 0.008],
        )
    };
    let spit = palms(0.0, 1.32).with(|p| {
        p.chest.y = 10.0;
        p.look.y = -0.5;
        p.face = face(&[(SURPRISE, 0.4), (ANGRY, 0.3)]);
    });
    let mut keys = vec![(0.0, palms(0.0, 1.22)), (0.35, spit), (0.55, palms(0.0, 1.20))];
    for i in 0..7 {
        keys.push((0.70 + 0.13 * i as f32, palms(if i % 2 == 0 { 0.05 } else { -0.05 }, 1.20)));
    }
    keys.push((1.7, palms(0.0, 1.20)));
    play(&keys, t)
}

// Things in the hands.

/// Bends the hat and puts it where the pose wants it.
pub fn dress(skel: &Skeleton, s: &mut Solved, p: &Pose) {
    let h = &p.own.hat;
    if h.off <= 0.001 && h.flat <= 0.001 {
        return;
    }
    let (at, turn) = (h.at / h.told.max(0.01), h.turn / h.told.max(0.01));
    let turn = Quat::from_rotation_y(turn.x.to_radians())
        * Quat::from_rotation_x(turn.y.to_radians())
        * Quat::from_rotation_z(-turn.z.to_radians());
    skel.doff(s, at, turn, h.off.clamp(0.0, 1.0), 1.0 - 0.78 * h.flat.clamp(0.0, 1.0));
}

fn pot_model(p: &mut ChildSpawnerCommands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let clay = mats.add(StandardMaterial { base_color: Color::srgb_u8(118, 58, 40), perceptual_roughness: 0.38, ..default() });
    let mut put = |m: Mesh, t: Transform| {
        p.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(clay.clone()), t));
    };
    // The handle is in the palm, the spout points the way the fingers do.
    let c = v(0.0, 0.0, 0.098);
    put(Sphere::new(0.056).mesh().uv(24, 14), Transform::from_translation(c).with_scale(v(1.0, 0.80, 1.0)));
    put(Cylinder::new(0.030, 0.012).mesh().resolution(20).build(), Transform::from_translation(c - Vec3::Y * 0.044));
    put(Cylinder::new(0.033, 0.010).mesh().resolution(20).build(), Transform::from_translation(c + Vec3::Y * 0.042));
    put(Sphere::new(0.010).mesh().uv(12, 8), Transform::from_translation(c + Vec3::Y * 0.054));
    let spout = v(0.0, 0.55, 0.83).normalize();
    put(
        ConicalFrustum { radius_top: 0.0075, radius_bottom: 0.018, height: 0.072 }.mesh().resolution(14).build(),
        Transform::from_translation(c + v(0.0, 0.010, 0.072)).with_rotation(Quat::from_rotation_arc(Vec3::Y, spout)),
    );
    put(
        Torus { minor_radius: 0.0072, major_radius: 0.032 }.mesh().minor_resolution(8).major_resolution(20).build(),
        Transform::from_translation(c - Vec3::Z * 0.066)
            .with_rotation(Quat::from_rotation_z(PI / 2.0))
            .with_scale(v(1.0, 1.0, 0.85)),
    );
}

fn cup_model(p: &mut ChildSpawnerCommands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let glaze = mats.add(StandardMaterial {
        base_color: Color::srgb_u8(196, 222, 205),
        perceptual_roughness: 0.22,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let tea = mats.add(StandardMaterial { base_color: Color::srgb_u8(196, 140, 52), perceptual_roughness: 0.1, ..default() });
    // A small bowl turned from an outline: outside, lip, inside.
    let line = [
        (0.0, -0.028),
        (0.017, -0.028),
        (0.017, -0.023),
        (0.029, -0.008),
        (0.034, 0.026),
        (0.0315, 0.026),
        (0.026, -0.006),
        (0.0, -0.019),
    ];
    p.spawn((Mesh3d(meshes.add(turned(&line, 24))), MeshMaterial3d(glaze), Transform::default()));
    p.spawn((
        Mesh3d(meshes.add(Circle::new(0.0305).mesh().resolution(24).build())),
        MeshMaterial3d(tea),
        Transform::from_xyz(0.0, 0.016, 0.0).with_rotation(Quat::from_rotation_x(-PI / 2.0)),
    ));
}

/// A round thing from its outline: distance from the middle, and height.
fn turned(line: &[(f32, f32)], n: usize) -> Mesh {
    let (mut at, mut index) = (vec![], vec![]);
    for (r, y) in line {
        at.extend((0..=n).map(|i| {
            let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
            [r * s, *y, r * c]
        }));
    }
    let w = n as u32 + 1;
    for i in 0..line.len() as u32 - 1 {
        for j in 0..n as u32 {
            let a = i * w + j;
            index.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_indices(bevy::mesh::Indices::U32(index))
        .with_computed_smooth_normals()
}

/// What each actor has been given: the things for both hands, and the tea in the air.
#[derive(Default)]
pub struct Given {
    hands: Vec<(usize, usize, Entity)>,
    tea: Option<Entity>,
    /// Frames since then.
    age: u8,
}

/// Gives them their things, and shows what the pose holds. Runs after the pose is set.
pub fn tools(
    mut commands: Commands,
    actors: Query<(Entity, &Actor)>,
    mut given: Local<HashMap<Entity, Given>>,
    mut parts: Query<(&mut Visibility, &mut Transform), Without<Actor>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    given.retain(|e, _| actors.contains(*e));
    for (root, a) in &actors {
        let (SwingStyle::Flow, Some(skel), Some(pose)) = (a.style, &a.skel, &a.pose) else { continue };
        let k = skel.size;
        let g = given.entry(root).or_insert_with(|| {
            let mut g = Given::default();
            for (i, tool) in TOOLS.iter().enumerate() {
                for s in 0..2 {
                    let (bone, at) = skel.grasp(s);
                    let e =
                        commands.spawn((at.with_scale(Vec3::splat(k * 1.12)), Visibility::Hidden, ChildOf(a.bones[bone]))).id();
                    commands.entity(e).with_children(|p| match tool {
                        Tool::Pot => pot_model(p, &mut meshes, &mut mats),
                        Tool::Cup => cup_model(p, &mut meshes, &mut mats),
                    });
                    g.hands.push((i, s, e));
                }
            }
            let tea = StandardMaterial { base_color: Color::srgb_u8(205, 150, 62), perceptual_roughness: 0.08, ..default() };
            let e = commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.0032, 1.0).mesh().resolution(8).build())),
                MeshMaterial3d(mats.add(tea)),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(root),
            ));
            g.tea = Some(e.id());
            g
        });
        let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
        // At first they are specks in the hand, so that they are ready to be drawn when needed.
        g.age = g.age.saturating_add(1);
        let speck = (2..8).contains(&g.age);
        for (i, s, e) in &g.hands {
            if let Ok((mut vis, mut at)) = parts.get_mut(*e) {
                let held = pose.own.holds[*i][*s] > 0.5;
                vis.set_if_neq(show(held || speck));
                at.scale = Vec3::splat(k * if held { 1.12 } else { 0.002 });
            }
        }
        if let Some((mut vis, mut t)) = g.tea.and_then(|e| parts.get_mut(e).ok()) {
            let long = pose.own.falls;
            vis.set_if_neq(show(long > 0.05));
            let base =
                Transform::from_translation(pose.root * k).with_rotation(Quat::from_rotation_y(pose.root_yaw.to_radians()));
            *t = base
                * Transform::from_translation((pose.own.tea - Vec3::Y * long * 0.5) * k).with_scale(v(k, long.max(0.01) * k, k));
        }
    }
}
