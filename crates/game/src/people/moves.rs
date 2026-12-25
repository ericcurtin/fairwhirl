// SPDX-License-Identifier: Apache-2.0
//! Poses and moves, written as numbers. The swing is a row of key positions,
//! from address (1) over the top (4) and impact (7) to the finish (10).

use super::rig::{Foot, Hand, Pose, play};
use crate::play::Feeling;
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Feet shoulder wide, arms down.
pub fn stand() -> Pose {
    Pose {
        hips: v(0.0, -0.006, -0.01),
        hip: v(0.0, 3.0, 0.0),
        chest: v(0.0, 2.0, 0.0),
        look: v(0.0, 0.0, 1.0),
        feet: [Foot { at: v(0.13, 0.0, 0.10), yaw: 14.0, heel: 0.0 }, Foot { at: v(-0.13, 0.0, 0.10), yaw: -14.0, heel: 0.0 }],
        hands: [
            Hand { at: v(0.27, 0.80, 0.06), palm: v(-1.0, 0.0, -0.2), fingers: v(0.05, -1.0, 0.15), curl: 0.28, ..default() },
            Hand { at: v(-0.27, 0.80, 0.06), palm: v(1.0, 0.0, -0.2), fingers: v(-0.05, -1.0, 0.15), curl: 0.28, ..default() },
        ],
        grip: v(0.27, 0.86, 0.06),
        shaft: v(0.32, -0.70, 0.62),
        club_face: v(1.0, 0.0, 0.0),
        ..default()
    }
}

/// Standing with the club in the lead hand.
pub fn hold_club() -> Pose {
    stand().with(|p| {
        p.hands[0].lock = 1.0;
        p.grip = v(0.29, 0.90, 0.10);
        p.shaft = v(0.25, -0.76, 0.52);
    })
}

/// Sizes of one swing for one person and club.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub club: Club,
    /// Club length and ball place, for the reference person.
    pub len: f32,
    pub ball: Vec3,
    pub lean: f32,
    pub style: SwingStyle,
}

impl Stance {
    pub fn new(club: Club, length: f32, size: f32, style: SwingStyle) -> Self {
        let len = length / size;
        let (x, lie, hands): (f32, f32, f32) = match club {
            Club::Putter => (0.05, 71.0, 0.30),
            Club::Driver => (0.17, 50.0, 0.35),
            c if c.is_wood() => (0.13, 52.0, 0.34),
            Club::Hybrid4 => (0.09, 55.0, 0.33),
            c if c.is_wedge() => (0.0, 60.0, 0.30),
            _ => (0.04, 57.0, 0.32),
        };
        Self { club, len, ball: v(x, 0.0, hands + len * lie.to_radians().cos()), lean: 34.0, style }
    }

    fn head(&self) -> Vec3 {
        // The face stands just behind the ball.
        self.ball - v(0.035, 0.0, 0.0)
    }

    /// Club held so that its head is at the ball, with the grip at `x`.
    fn at_ball(&self, p: &mut Pose, x: f32) {
        let h = self.head();
        let hands = h.z - self.len * self.angle().cos();
        let dx = h.x - x;
        let dz = h.z - hands;
        let dy = (self.len * self.len - dx * dx - dz * dz).max(0.05).sqrt();
        p.grip = v(x, h.y + dy, hands);
        p.shaft = (h - p.grip).normalize();
        p.club_face = Vec3::X;
    }

    fn angle(&self) -> f32 {
        ((self.ball.z
            - match self.club {
                Club::Putter => 0.30,
                Club::Driver => 0.35,
                c if c.is_wood() => 0.34,
                Club::Hybrid4 => 0.33,
                c if c.is_wedge() => 0.30,
                _ => 0.32,
            })
            / self.len)
            .clamp(0.1, 0.95)
            .acos()
    }

    fn width(&self) -> f32 {
        match self.club {
            Club::Driver => 0.27,
            c if c.is_wood() => 0.25,
            Club::Putter => 0.15,
            c if c.is_wedge() => 0.17,
            _ => 0.21,
        }
    }

    fn see_ball(&self) -> Vec3 {
        (self.ball - v(0.0, 1.50, 0.33)).normalize()
    }

    /// Normal of the swing plane. The face always looks along the path.
    fn plane(&self) -> Vec3 {
        let a = self.angle();
        v(0.0, a.cos(), a.sin())
    }

    fn face(&self, shaft: Vec3) -> Vec3 {
        self.plane().cross(shaft).normalize_or(Vec3::X)
    }

    pub fn address(&self) -> Pose {
        let w = self.width();
        let putt = self.club == Club::Putter;
        let mut p = stand().with(|p| {
            p.hips = v(0.0, -0.055, -0.105);
            p.hip = v(0.0, 17.0, 0.0);
            p.chest = v(0.0, self.lean, if putt { 0.0 } else { -4.0 });
            p.look = self.see_ball();
            p.feet = [
                Foot { at: v(w, 0.0, 0.10), yaw: if putt { 4.0 } else { 20.0 }, heel: 0.0 },
                Foot { at: v(-w, 0.0, 0.10), yaw: if putt { -4.0 } else { -10.0 }, heel: 0.0 },
            ];
            p.hands[0].lock = 1.0;
            p.hands[1].lock = 1.0;
        });
        self.at_ball(&mut p, if putt { 0.05 } else { 0.07 });
        p
    }

    /// Key positions of a full swing.
    fn key(&self, n: usize) -> Pose {
        let a = self.address();
        let full = match self.style {
            SwingStyle::Elegant => 1.05,
            SwingStyle::Smooth => 0.93,
            _ => 1.0,
        };
        let set = |hips: Vec3, hip: Vec3, chest: Vec3, grip: Vec3, shaft: Vec3| {
            a.with(|p| {
                p.hips = hips;
                p.hip = v(hip.x * full, hip.y, hip.z);
                p.chest = v(chest.x * full, chest.y + self.lean - 34.0, chest.z);
                p.grip = grip;
                p.shaft = shaft.normalize();
                p.club_face = self.face(p.shaft);
            })
        };
        let trail = |p: &mut Pose, heel: f32, yaw: f32, x: f32| {
            p.feet[1].heel = heel;
            p.feet[1].yaw = yaw;
            p.feet[1].at.x += x;
        };
        match n {
            1 => a,
            2 => set(
                v(-0.02, -0.055, -0.10),
                v(-12.0, 17.0, 0.0),
                v(-34.0, 34.0, -2.0),
                v(-0.33, 0.88, 0.34),
                v(-0.97, 0.04, 0.08),
            ),
            3 => {
                set(v(-0.04, -0.055, -0.09), v(-30.0, 16.0, 1.0), v(-68.0, 33.0, 1.0), v(-0.49, 1.17, 0.24), v(0.08, 0.93, -0.36))
            }
            4 => set(
                v(-0.045, -0.05, -0.085),
                v(-46.0, 14.0, 2.0),
                v(-95.0, 30.0, 4.0),
                v(-0.35, 1.60, 0.10),
                v(0.93, 0.02, -0.30),
            )
            .with(|p| p.feet[0].heel = 6.0),
            5 => {
                set(v(0.04, -0.075, -0.08), v(-4.0, 18.0, -2.0), v(-58.0, 34.0, -3.0), v(-0.47, 1.16, 0.19), v(0.02, 0.86, -0.52))
            }
            6 => set(
                v(0.08, -0.06, -0.07),
                v(24.0, 15.0, -4.0),
                v(-18.0, 36.0, -10.0),
                v(-0.19, 0.84, 0.29),
                v(-0.97, 0.03, -0.12),
            )
            .with(|p| trail(p, 8.0, -6.0, 0.0)),
            7 => {
                let mut p = set(v(0.10, -0.03, -0.07), v(40.0, 11.0, -4.0), v(12.0, 35.0, -15.0), Vec3::ZERO, Vec3::NEG_Y);
                self.at_ball(&mut p, if self.club.is_wood() { 0.16 } else { 0.15 });
                trail(&mut p, 18.0, 0.0, 0.01);
                p
            }
            8 => set(v(0.12, -0.02, -0.07), v(58.0, 8.0, -2.0), v(44.0, 33.0, -16.0), v(0.40, 0.88, 0.40), v(0.90, 0.02, 0.36))
                .with(|p| trail(p, 36.0, 12.0, 0.03)),
            9 => set(v(0.14, 0.0, -0.05), v(76.0, 4.0, 0.0), v(82.0, 22.0, -10.0), v(0.47, 1.26, 0.24), v(0.10, 0.92, -0.32))
                .with(|p| {
                    trail(p, 58.0, 30.0, 0.06);
                    p.look = v(0.86, 0.0, 0.42);
                }),
            _ => set(v(0.16, 0.012, -0.02), v(92.0, 0.0, 2.0), v(114.0, 3.0, -2.0), v(0.14, 1.60, -0.16), v(-0.62, -0.42, 0.55))
                .with(|p| {
                    trail(p, 76.0, 52.0, 0.09);
                    p.look = v(1.0, 0.16, 0.02);
                    p.feet[0].yaw = 34.0;
                }),
        }
    }

    /// Club back by a pull of 0 to 1.1.
    pub fn back(&self, pull: f32) -> Pose {
        if self.club == Club::Putter {
            return self.stroke(-pull.min(1.1));
        }
        if self.slaps(pull) {
            return self.wind_up(pull);
        }
        let keys = [(0.0, self.key(1)), (0.30, self.key(2)), (0.62, self.key(3)), (1.0, self.key(4))];
        play(&keys, pull.min(1.03))
    }

    /// On the way down: 0 at the top, 1 at the ball.
    pub fn down(&self, k: f32, power: f32) -> Pose {
        if self.club == Club::Putter {
            return self.stroke(-power * (1.0 - k) * (1.0 - k * 0.4));
        }
        let top = if power > 0.92 { self.key(4) } else { self.back(power) };
        let p = power.clamp(0.0, 1.0);
        let keys = [
            (0.0, top),
            (0.42, top.mix(&self.key(5), (p * 0.95).clamp(0.25, 0.95))),
            (0.74, self.key(2).mix(&self.key(6), p.max(0.4))),
            (1.0, self.key(7)),
        ];
        play(&keys, k)
    }

    /// Seconds after the strike.
    pub fn through(&self, t: f32, power: f32) -> Pose {
        if self.club == Club::Putter {
            let s = (t / 0.42).min(1.0);
            let out = self.stroke(power * 0.95 * (s * std::f32::consts::FRAC_PI_2).sin());
            let look = ((t - 0.5) / 0.6).clamp(0.0, 1.0);
            return out.with(|p| {
                p.look = p.look.lerp(v(0.95, -0.35, 0.25), look);
                p.chest.y -= 8.0 * look;
            });
        }
        if self.slaps(power) {
            return self.slap_through(t);
        }
        let p = power.clamp(0.25, 1.0);
        let round = ((p - 0.45) / 0.45).clamp(0.0, 1.0);
        let slow = 1.25 - 0.25 * p;
        let end = self.key(9).mix(&self.key(8), 0.35 * (1.0 - round)).mix(&self.key(10), round);
        let settle = end.with(|q| {
            q.grip.y -= 0.03;
            q.chest.y += 1.0;
        });
        let easy = hold_club().with(|q| {
            q.root_yaw = 60.0;
            q.look = v(0.5, 0.12, 0.85);
        });
        let keys = [
            (0.0, self.key(7)),
            (0.075 * slow, self.key(7).mix(&self.key(8), 0.55 + 0.45 * p)),
            (0.20 * slow, self.key(8).mix(&self.key(9), 0.35 + 0.65 * p)),
            (0.52 * slow, end),
            (0.95 * slow, settle),
            (2.3, settle),
            (3.3, easy),
        ];
        play(&keys, t)
    }

    /// A putt: arms and shoulders as one, `x` from -1.1 to 1.
    fn stroke(&self, x: f32) -> Pose {
        let a = self.address();
        let s = x * 0.30;
        a.with(|p| {
            // Swings about a point between the shoulders.
            let hub = v(p.grip.x, 1.32, 0.16);
            let q = Quat::from_axis_angle(v(0.0, 0.28, 0.96).normalize(), s * 1.15);
            p.grip = hub + q * (p.grip - hub);
            p.shaft = q * p.shaft;
            p.club_face = q * p.club_face;
            p.chest.x += s * 12.0;
            p.chest.z += -s * 16.0;
            p.look = self.see_ball();
        })
    }

    pub fn slaps(&self, power: f32) -> bool {
        self.style == SwingStyle::SlapShot && (self.club.is_wood() || self.club == Club::Hybrid4) && power > 0.55
    }

    /// Runs `x` metres from the ball; the feet step by themselves.
    fn stride(&self, p: &mut Pose, x: f32, lift: f32) {
        p.root.x = x;
        let phase = x / 0.62 * std::f32::consts::PI;
        for s in 0..2 {
            let a = phase + s as f32 * std::f32::consts::PI;
            let f = &mut p.feet[s];
            f.at.x = (if s == 0 { 0.16 } else { -0.16 }) - a.cos() * 0.24;
            f.at.y = a.sin().max(0.0) * 0.17 * lift;
            f.heel = a.sin().max(0.0) * 45.0 * lift;
            f.at.z = 0.10;
        }
        p.hips.y += -0.05 + 0.035 * (phase * 2.0).cos() * lift;
    }

    /// Steps back from the ball and lifts the club like a stick.
    fn wind_up(&self, pull: f32) -> Pose {
        let k = ((pull - 0.0) / 1.0).clamp(0.0, 1.05);
        let a = self.address();
        let far = -1.9 * k * k.min(1.0);
        let mut p = a.with(|p| {
            p.hips = v(-0.04, -0.09, -0.08);
            p.hip = v(-20.0 * k, 16.0, 0.0);
            p.chest = v(-52.0 * k, 26.0, 4.0 * k);
            p.grip = a.grip.lerp(v(-0.26, 1.14, 0.34), k);
            p.shaft = a.shaft.lerp(v(-0.72, 0.66, -0.20), k).normalize();
            p.club_face = self.face(p.shaft);
            p.spread = 0.30 * k;
            p.look = (self.ball - v(far, 1.55, 0.2)).normalize();
            p.face[5] = 0.8 * k;
        });
        self.stride(&mut p, far, k.min(1.0) * 0.8);
        p
    }

    /// The run to the ball: `k` 0 to 1 at the strike.
    pub fn slap_down(&self, k: f32) -> Pose {
        let start = self.wind_up(1.0);
        let run = k.clamp(0.0, 1.0);
        let far = -1.9 * (1.0 - run.powf(1.25));
        let high = start.with(|p| {
            p.chest = v(-88.0, 22.0, 8.0);
            p.hip = v(-30.0, 14.0, 2.0);
            p.grip = v(-0.42, 1.42, 0.10);
            p.shaft = v(-0.42, 0.90, -0.12).normalize();
            p.club_face = self.face(p.shaft);
            p.spread = 0.40;
        });
        let mut hit = self.key(7).with(|p| {
            p.spread = 0.40;
            p.hips = v(0.12, -0.13, -0.08);
            p.chest = v(22.0, 36.0 + self.lean - 34.0, -16.0);
            p.hip = v(44.0, 12.0, -4.0);
            p.face[5] = 1.0;
            p.face[8] = 0.6;
        });
        self.at_ball(&mut hit, 0.16);
        let keys = [
            (0.0, start),
            (0.55, high),
            (
                0.80,
                self.key(5).with(|p| {
                    p.spread = 0.40;
                    p.shaft = v(-0.55, 0.80, -0.20).normalize();
                    p.club_face = self.face(p.shaft);
                }),
            ),
            (0.92, self.key(6).with(|p| p.spread = 0.40)),
            (1.0, hit),
        ];
        let mut p = play(&keys, run);
        let (feet, y) = (p.feet, p.hips.y);
        self.stride(&mut p, far, 1.0);
        // Plants the lead foot for the blow.
        let plant = ((run - 0.78) / 0.22).clamp(0.0, 1.0);
        for s in 0..2 {
            p.feet[s].at = p.feet[s].at.lerp(feet[s].at + v(if s == 0 { 0.10 } else { -0.10 }, 0.0, 0.0), plant);
            p.feet[s].heel += (feet[s].heel - p.feet[s].heel) * plant;
        }
        p.hips.y += (y - p.hips.y) * plant;
        p.look = (self.ball - v(far, 1.45, 0.25)).normalize();
        p
    }

    fn slap_through(&self, t: f32) -> Pose {
        let hit = self.slap_down(1.0);
        let slide = |x: f32, f: &mut Pose| f.root.x = x;
        let a = self.key(8).with(|p| {
            p.spread = 0.40;
            slide(0.22, p);
            p.face[8] = 0.9;
            p.face[5] = 0.9;
        });
        let b = self.key(9).with(|p| {
            p.spread = 0.34;
            slide(0.42, p);
            p.hips = v(0.24, -0.06, -0.02);
            // The trail leg kicks up behind.
            p.feet[1] = Foot { at: v(-0.30, 0.34, 0.02), yaw: 20.0, heel: 74.0 };
            p.grip = v(0.52, 1.44, 0.22);
            p.shaft = v(0.62, 0.72, -0.30).normalize();
            p.club_face = self.face(p.shaft);
            p.look = v(0.95, 0.1, 0.25);
            p.face[8] = 0.8;
        });
        let c = hold_club().with(|p| {
            slide(0.70, p);
            p.root_yaw = 72.0;
            p.feet[1].at = v(-0.17, 0.0, 0.02);
            p.feet[0].at = v(0.17, 0.0, 0.16);
            p.chest = v(0.0, 6.0, 0.0);
            p.look = v(0.25, 0.22, 0.95);
            // Hand above the eyes, looking for the ball.
            p.hands[1] = Hand {
                at: v(-0.10, 1.66, 0.20),
                palm: v(0.0, -1.0, 0.1),
                fingers: v(0.9, 0.05, 0.35),
                curl: 0.1,
                elbow: v(-0.6, 0.6, 0.0),
                ..default()
            };
        });
        play(&[(0.0, hit), (0.08, a), (0.24, b), (0.50, b), (1.0, c), (3.0, c)], t)
    }
}

/// Between shots.
pub fn wait(style: SwingStyle, t: f32) -> Pose {
    let base = hold_club();
    let sway = (t * 0.55).sin();
    base.with(|p| {
        p.hips.x += 0.018 * sway;
        p.hip.z += 1.6 * sway;
        p.chest.x += 5.0 * (t * 0.37).sin();
        p.look = v(0.35 * (t * 0.31).sin(), -0.03, 1.0);
        if style == SwingStyle::Elegant {
            p.hands[1] = hip_hand(1);
        }
    })
}

/// A hand on the hip.
fn hip_hand(s: usize) -> Hand {
    let k = if s == 0 { 1.0 } else { -1.0 };
    Hand {
        at: v(0.175 * k, 0.99, 0.05),
        palm: v(-k, -0.15, 0.0),
        fingers: v(-0.35 * k, -0.45, 0.85),
        curl: 0.25,
        elbow: v(0.9 * k, 0.2, -0.5),
        ..default()
    }
}

fn fist(at: Vec3, up: Vec3) -> Hand {
    Hand { at, palm: v(0.0, 0.0, -1.0), fingers: up, curl: 1.0, ..default() }
}

fn face(list: &[(usize, f32)]) -> [f32; 11] {
    let mut f = [0.0; 11];
    list.iter().for_each(|(i, w)| f[*i] = *w);
    f
}

const SMILE: usize = 2;
const LAUGH: usize = 3;
const FROWN: usize = 4;
const ANGRY: usize = 5;
const SURPRISE: usize = 6;
const SAD: usize = 7;
const JAW: usize = 8;
const SMIRK: usize = 9;
const BROWS: usize = 10;

/// What a golfer does after a shot, seconds since it ended.
pub fn feel(style: SwingStyle, f: Feeling, t: f32) -> Pose {
    match (style, f) {
        (SwingStyle::SlapShot, Feeling::Thrilled | Feeling::Record) => slap_joy(t),
        (SwingStyle::SlapShot, Feeling::Pleased) => roar(t),
        (SwingStyle::SlapShot, Feeling::Cross) => argue(t),
        (SwingStyle::SlapShot, Feeling::Furious) => throw_club(t),
        (SwingStyle::Elegant, Feeling::Thrilled | Feeling::Record) => star(t),
        (SwingStyle::Elegant, Feeling::Pleased) => wink(t),
        (SwingStyle::Elegant, Feeling::Calm) => film(t),
        (SwingStyle::Elegant, Feeling::Cross) => shrug(t),
        (_, Feeling::Thrilled | Feeling::Record) => jump(t),
        (_, Feeling::Pleased) => pump(t),
        (_, Feeling::Cross) => shake_head(t),
        (_, Feeling::Furious) => despair(t),
        (_, Feeling::Calm) => nod(t),
    }
}

/// A run in place with a fist wheeling, then both arms up.
fn slap_joy(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 1.0), (JAW, 0.7), (BROWS, 0.6)]));
    if t < 1.5 {
        let a = t * 13.0;
        return base.with(|p| {
            let r = v(-0.34, 1.52, 0.18) + v(0.0, a.sin() * 0.24, a.cos() * 0.24);
            p.hands[1] = fist(r, v(0.0, 0.6, 0.6));
            let step = t * 9.5;
            for s in 0..2 {
                let k = (step + s as f32 * std::f32::consts::PI).sin().max(0.0);
                p.feet[s].at.y = k * 0.26;
                p.feet[s].heel = k * 30.0;
            }
            p.hips.y -= 0.03 - 0.04 * (step * 2.0).sin().abs();
            p.chest = v(12.0 * (step).sin(), 8.0, 4.0 * (step).cos());
            p.grip = v(0.42, 1.10, 0.18);
            p.shaft = v(0.55, 0.78, 0.2);
        });
    }
    let u = t - 1.5;
    let drop = base.with(|p| {
        // Down on one knee, arms wide to the crowd.
        p.hips = v(0.0, -0.40, 0.06);
        p.hip = v(0.0, -4.0, 0.0);
        p.chest = v(0.0, -14.0, 0.0);
        p.look = v(0.0, 0.55, 1.0);
        p.feet[0] = Foot { at: v(0.16, 0.0, 0.36), yaw: 8.0, heel: 0.0 };
        p.feet[1] = Foot { at: v(-0.14, 0.02, -0.34), yaw: 0.0, heel: 72.0 };
        p.hands[1] = fist(v(-0.62, 1.42, 0.16), v(-0.4, 0.9, 0.1));
        p.grip = v(0.58, 1.10, 0.18);
        p.shaft = v(0.42, 0.86, 0.1);
    });
    let up = drop.with(|p| {
        p.hands[1] = fist(v(-0.36, 1.62, 0.18), v(-0.1, 1.0, 0.0));
        p.grip = v(0.40, 1.24, 0.18);
        p.shaft = v(0.10, 0.99, 0.0);
    });
    play(&[(0.0, base.with(|p| p.hips.y = 0.05)), (0.35, drop), (0.8, up), (1.15, drop), (1.5, up), (2.1, drop), (9.0, drop)], u)
}

fn roar(t: f32) -> Pose {
    let base = hold_club();
    let a = base.with(|p| {
        p.hands[1] = fist(v(-0.05, 1.22, 0.24), v(0.6, 0.4, 0.1));
        p.hands[1].elbow = v(-0.8, 0.3, 0.0);
        p.face = face(&[(ANGRY, 0.4), (JAW, 0.8), (SMILE, 0.6)]);
        p.chest = v(0.0, -6.0, 0.0);
        p.look = v(0.2, 0.15, 1.0);
    });
    let b = a.with(|p| {
        p.hands[1] = fist(v(-0.42, 1.30, 0.34), v(-0.1, 1.0, 0.15));
        p.chest = v(-10.0, 12.0, 3.0);
        p.hips = v(0.0, -0.08, 0.0);
        p.face = face(&[(LAUGH, 0.8), (JAW, 0.6)]);
    });
    play(
        &[
            (0.0, base),
            (0.25, a),
            (0.45, a.with(|p| p.hands[1].at.z += 0.08)),
            (0.6, a),
            (0.95, b),
            (1.2, b.with(|p| p.hands[1].at.y -= 0.12)),
            (1.6, b),
            (2.6, base.with(|p| p.face = face(&[(SMILE, 0.9)]))),
            (9.0, base),
        ],
        t,
    )
}

/// Leans over the grass and tells the ball what it did wrong.
fn argue(t: f32) -> Pose {
    let base = hold_club();
    let lean = base.with(|p| {
        p.chest = v(10.0, 38.0, 0.0);
        p.hip = v(0.0, 18.0, 0.0);
        p.hips = v(0.0, -0.05, -0.12);
        p.look = v(0.1, -0.85, 0.6);
        p.hands[1] =
            Hand { at: v(-0.16, 0.98, 0.62), palm: v(0.6, -0.4, 0.0), fingers: v(0.1, -0.55, 0.85), curl: 0.55, ..default() };
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.5), (FROWN, 0.5)]);
    });
    let poke = lean.with(|p| {
        p.hands[1].at += v(0.02, -0.12, 0.10);
        p.face[JAW] = 0.95;
        p.chest.y += 5.0;
    });
    let arms = base.with(|p| {
        p.chest = v(0.0, -4.0, 0.0);
        p.look = v(0.0, 0.65, 0.8);
        p.hands[1] =
            Hand { at: v(-0.55, 1.10, 0.28), palm: v(0.1, 1.0, 0.2), fingers: v(-0.7, 0.1, 0.6), curl: 0.2, ..default() };
        p.face = face(&[(SAD, 0.7), (JAW, 0.7), (BROWS, 0.8)]);
    });
    play(
        &[
            (0.0, base),
            (0.35, lean),
            (0.55, poke),
            (0.72, lean),
            (0.90, poke),
            (1.08, lean),
            (1.25, poke),
            (1.5, lean),
            (2.0, arms),
            (2.7, arms),
            (3.4, base),
            (9.0, base),
        ],
        t,
    )
}

/// The club leaves his hands. The path of the club is drawn by the caller.
fn throw_club(t: f32) -> Pose {
    let base = hold_club();
    let up = base.with(|p| {
        p.hands[0].lock = 1.0;
        p.hands[1].lock = 1.0;
        p.grip = v(-0.26, 1.66, -0.12);
        p.shaft = v(-0.45, 0.35, -0.82);
        p.chest = v(-38.0, -8.0, 0.0);
        p.feet[0].at = v(0.2, 0.0, 0.26);
        p.feet[1].at = v(-0.18, 0.0, -0.04);
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.8)]);
        p.look = v(0.3, 0.2, 0.9);
    });
    let gone = base.with(|p| {
        p.hands[0].lock = 0.0;
        p.hands[1].lock = 0.0;
        p.hands[0] = Hand { at: v(0.30, 1.20, 0.55), palm: v(0.0, -1.0, 0.0), fingers: v(0.2, 0.1, 1.0), curl: 0.1, ..default() };
        p.hands[1] =
            Hand { at: v(-0.08, 1.22, 0.58), palm: v(0.0, -1.0, 0.0), fingers: v(0.2, 0.1, 1.0), curl: 0.1, ..default() };
        p.chest = v(24.0, 26.0, 0.0);
        p.hips = v(0.04, -0.06, 0.05);
        p.feet[0].at = v(0.2, 0.0, 0.30);
        p.feet[1] = Foot { at: v(-0.16, 0.0, -0.06), yaw: 0.0, heel: 35.0 };
        p.grip = v(0.1, 1.3, 0.8);
        p.face = face(&[(ANGRY, 1.0), (JAW, 1.0)]);
        p.look = v(0.2, 0.1, 1.0);
    });
    let sorry = stand().with(|p| {
        // Hands on the head: that was a good club.
        for s in 0..2 {
            let k = if s == 0 { 1.0 } else { -1.0 };
            p.hands[s] = Hand {
                at: v(0.12 * k, 1.68, 0.02),
                palm: v(-0.4 * k, -0.9, 0.0),
                fingers: v(-0.7 * k, 0.4, -0.2),
                curl: 0.25,
                elbow: v(0.9 * k, 0.7, 0.3),
                ..default()
            };
        }
        p.face = face(&[(SURPRISE, 0.8), (SAD, 0.6), (JAW, 0.4)]);
        p.look = v(0.2, 0.05, 1.0);
    });
    play(
        &[
            (0.0, base),
            (0.45, up),
            (0.62, up),
            (0.80, gone),
            (1.15, gone),
            (1.75, sorry),
            (3.2, sorry),
            (4.2, stand()),
            (9.0, stand()),
        ],
        t,
    )
}

/// When the club flies, and for how long.
pub const THROW: (f32, f32) = (0.78, 1.5);

fn star(t: f32) -> Pose {
    let base = hold_club();
    let high = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.34, 1.86, 0.10), palm: v(0.2, 0.0, 1.0), fingers: v(-0.15, 1.0, 0.05), curl: 0.05, ..default() };
        p.grip = v(0.38, 1.38, 0.14);
        p.shaft = v(0.24, 0.95, 0.0);
        p.chest = v(0.0, -8.0, 4.0);
        p.look = v(-0.1, 0.3, 1.0);
        p.hips.y = 0.02;
        p.face = face(&[(LAUGH, 1.0), (BROWS, 0.7), (JAW, 0.35)]);
        p.feet[1] = Foot { at: v(-0.12, 0.0, 0.05), yaw: -10.0, heel: 28.0 };
    });
    let wave = |s: f32| {
        high.with(|p| {
            p.hands[1].at.x += s * 0.09;
            p.hands[1].fingers.x += s * 0.5;
            p.root_yaw = 0.0;
        })
    };
    let hop = high.with(|p| p.hips.y = 0.05);
    play(
        &[
            (0.0, base),
            (0.4, hop),
            (0.65, high),
            (0.9, wave(1.0)),
            (1.1, wave(-1.0)),
            (1.3, wave(1.0)),
            (1.5, wave(-1.0)),
            (1.7, wave(1.0)),
            (2.1, wave(0.0)),
            (3.0, wink(1.2)),
            (9.0, wink(1.2)),
        ],
        t,
    )
}

fn wink(t: f32) -> Pose {
    let base = hold_club().with(|p| {
        p.hands[1] = hip_hand(1);
        p.hip.z = -4.0;
        p.hips.x = -0.02;
        p.face = face(&[(SMILE, 0.8)]);
    });
    let point = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.26, 1.34, 0.52), palm: v(0.3, -0.9, 0.0), fingers: v(0.05, 0.25, 1.0), curl: 0.45, ..default() };
        p.tilt = -8.0;
        p.chest = v(6.0, 0.0, -2.0);
        p.face = face(&[(SMILE, 1.0), (0, 1.0), (SMIRK, 0.4), (BROWS, 0.3)]);
    });
    let soft = point.with(|p| p.face[0] = 0.0);
    play(&[(0.0, base), (0.4, soft), (0.6, point), (0.95, point), (1.1, soft), (1.6, soft), (2.2, base), (9.0, base)], t)
}

/// Holds up her phone and talks to it.
fn film(t: f32) -> Pose {
    let base = hold_club();
    let up = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.30, 1.52, 0.44),
            palm: v(0.25, 0.0, -1.0),
            fingers: v(0.3, 0.95, 0.05),
            curl: 0.35,
            elbow: v(-0.3, -0.2, 0.0),
            ..default()
        };
        p.look = v(-0.42, 0.02, 0.85);
        p.chest = v(-8.0, -3.0, -2.0);
        p.face = face(&[(SMILE, 0.9), (BROWS, 0.3)]);
        p.tilt = 5.0;
    });
    let talk = |j: f32| up.with(|p| p.face[JAW] = j);
    play(
        &[
            (0.0, base),
            (0.5, up),
            (0.8, talk(0.4)),
            (0.95, talk(0.05)),
            (1.1, talk(0.5)),
            (1.25, talk(0.1)),
            (1.4, talk(0.4)),
            (1.6, up),
            (2.4, up),
            (3.2, base),
            (9.0, base),
        ],
        t,
    )
}

/// Seconds in which the phone is in her hand.
pub const PHONE: (f32, f32) = (0.2, 3.0);

fn shrug(t: f32) -> Pose {
    let base = hold_club();
    let up = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.44, 1.12, 0.26), palm: v(0.1, 1.0, 0.1), fingers: v(-0.75, 0.1, 0.6), curl: 0.15, ..default() };
        p.chest = v(0.0, -2.0, 0.0);
        p.tilt = 9.0;
        p.face = face(&[(SMIRK, 0.9), (BROWS, 0.8), (FROWN, 0.2)]);
    });
    let hip = base.with(|p| {
        p.hands[1] = hip_hand(1);
        p.tilt = -4.0;
        p.look = v(0.2, -0.1, 1.0);
        p.face = face(&[(SMIRK, 0.6)]);
    });
    play(&[(0.0, base), (0.4, up), (1.2, up), (1.8, hip), (9.0, hip)], t)
}

fn jump(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 0.9), (JAW, 0.3), (BROWS, 0.6)]));
    let crouch = base.with(|p| {
        p.hips.y = -0.14;
        p.chest = v(0.0, 18.0, 0.0);
        p.hands[1] = fist(v(-0.30, 0.92, 0.16), v(0.0, 0.6, 0.5));
    });
    let air = base.with(|p| {
        p.root.y = 0.24;
        p.hands[1] = fist(v(-0.28, 1.86, 0.12), v(0.0, 1.0, 0.0));
        p.grip = v(0.34, 1.34, 0.14);
        p.shaft = v(0.18, 0.97, 0.0);
        p.chest = v(0.0, -6.0, 0.0);
        p.feet[0].heel = 40.0;
        p.feet[1].heel = 40.0;
        p.feet[1].at.z = -0.06;
        p.look = v(0.0, 0.35, 1.0);
    });
    let land = crouch.with(|p| {
        p.hips.y = -0.09;
        p.hands[1] = fist(v(-0.32, 1.40, 0.26), v(0.0, 1.0, 0.0));
    });
    play(
        &[
            (0.0, base),
            (0.22, crouch),
            (0.42, air),
            (0.62, land),
            (0.80, crouch),
            (1.0, air),
            (1.2, land),
            (1.6, base.with(|p| p.hands[1] = fist(v(-0.30, 1.30, 0.28), v(0.0, 1.0, 0.1)))),
            (2.6, base),
            (9.0, base),
        ],
        t,
    )
}

fn pump(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SMILE, 0.9)]));
    let up = base.with(|p| {
        p.hands[1] = fist(v(-0.28, 1.36, 0.32), v(0.0, 1.0, 0.1));
        p.look = v(0.1, 0.05, 1.0);
    });
    let pull = up.with(|p| {
        p.hands[1] = fist(v(-0.30, 1.10, 0.20), v(0.0, 0.8, 0.5));
        p.hips.y = -0.05;
        p.chest = v(-8.0, 10.0, 2.0);
        p.face = face(&[(SMILE, 1.0), (JAW, 0.3), (ANGRY, 0.2)]);
    });
    play(&[(0.0, base), (0.30, up), (0.48, pull), (0.75, pull), (1.3, base), (9.0, base)], t)
}

fn nod(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SMILE, 0.3)]));
    let down = base.with(|p| p.look = v(0.0, -0.38, 1.0));
    play(&[(0.0, base), (0.5, base), (0.7, down), (0.9, base), (1.1, down), (1.35, base), (9.0, base)], t)
}

fn shake_head(t: f32) -> Pose {
    let base = hold_club().with(|p| {
        p.face = face(&[(FROWN, 0.8), (SAD, 0.4)]);
        p.look = v(0.0, -0.35, 1.0);
        p.chest = v(0.0, 9.0, 0.0);
    });
    let side = |x: f32| base.with(|p| p.look.x = x);
    play(&[(0.0, base), (0.4, side(0.4)), (0.7, side(-0.4)), (1.0, side(0.35)), (1.3, side(-0.3)), (1.6, base), (9.0, base)], t)
}

fn despair(t: f32) -> Pose {
    let base = hold_club();
    let palm = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.03, 1.58, 0.17),
            palm: v(0.1, 0.0, -1.0),
            fingers: v(0.25, 1.0, 0.0),
            curl: 0.1,
            elbow: v(-0.5, 0.0, 0.4),
            ..default()
        };
        p.chest = v(0.0, 14.0, 0.0);
        p.look = v(0.0, -0.45, 0.9);
        p.face = face(&[(SAD, 1.0), (0, 0.9), (1, 0.9)]);
    });
    let up = palm.with(|p| {
        p.look = v(0.0, 0.7, 0.75);
        p.chest = v(0.0, -8.0, 0.0);
        p.hands[1] =
            Hand { at: v(-0.40, 1.16, 0.30), palm: v(0.1, 1.0, 0.1), fingers: v(-0.6, 0.1, 0.7), curl: 0.2, ..default() };
        p.face = face(&[(SAD, 0.8), (JAW, 0.6), (BROWS, 0.7)]);
    });
    play(&[(0.0, base), (0.4, palm), (1.3, palm), (1.8, up), (2.5, up), (3.2, base), (9.0, base)], t)
}

/// What people beside the course are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Watch {
    #[default]
    Idle,
    /// Follow the ball with the eyes.
    Track,
    Clap,
    Cheer,
    Gasp,
    Groan,
    Point,
}

/// A bystander. `r` is a random number that makes everyone different.
pub fn bystander(w: Watch, t: f32, r: f32, look: Vec3) -> Pose {
    let t = t + r * 20.0;
    let mut p = stand().with(|p| {
        p.hips.x = 0.02 * (t * (0.5 + r * 0.4)).sin();
        p.hip.z = 1.5 * (t * (0.5 + r * 0.4)).sin();
        p.chest.x = 4.0 * (t * 0.4).sin();
        p.look = look;
        p.feet[0].at.x += (r - 0.5) * 0.06;
        p.face = face(&[(SMILE, 0.3 + r * 0.4)]);
    });
    let kind = (r * 5.0) as u32;
    match w {
        Watch::Idle | Watch::Track => match kind {
            0 => {
                // Arms folded.
                p.hands[0] = Hand {
                    at: v(-0.10, 1.12, 0.21),
                    palm: v(0.0, 0.1, -1.0),
                    fingers: v(-1.0, 0.1, 0.0),
                    curl: 0.3,
                    elbow: v(0.7, 0.0, 0.0),
                    ..default()
                };
                p.hands[1] = Hand {
                    at: v(0.10, 1.16, 0.24),
                    palm: v(0.0, 0.1, -1.0),
                    fingers: v(1.0, 0.1, 0.0),
                    curl: 0.3,
                    elbow: v(-0.7, 0.0, 0.0),
                    ..default()
                };
            }
            1 => p.hands[1] = hip_hand(1),
            2 if w == Watch::Track => {
                p.hands[1] = Hand {
                    at: v(-0.09, 1.60, 0.20),
                    palm: v(0.0, -1.0, 0.0),
                    fingers: v(0.9, 0.1, 0.3),
                    curl: 0.1,
                    elbow: v(-0.7, 0.4, 0.0),
                    ..default()
                };
            }
            _ => {}
        },
        Watch::Clap => {
            let c = (t * (15.0 + r * 5.0)).sin() * 0.5 + 0.5;
            let y = 1.20 + r * 0.12;
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                p.hands[s] = Hand {
                    at: v(k * (0.025 + c * 0.11), y, 0.32),
                    palm: v(-k, 0.0, 0.0),
                    fingers: v(-0.1 * k, 0.75, 0.6),
                    curl: 0.08,
                    elbow: v(0.4 * k, 0.0, 0.0),
                    ..default()
                };
            }
            p.face = face(&[(SMILE, 0.9), (LAUGH, r * 0.6)]);
        }
        Watch::Cheer => {
            let hop = (t * (6.5 + r * 2.0)).sin().max(0.0);
            p.root.y = hop * 0.13 * (0.4 + r);
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                let wave = (t * 9.0 + s as f32 * 1.4).sin() * 0.08;
                p.hands[s] = fist(v(k * 0.30 + wave, 1.78 + hop * 0.08, 0.12), v(k * 0.1, 1.0, 0.0));
            }
            if kind == 1 {
                p.hands[0] = stand().hands[0];
            }
            p.chest.y = -5.0;
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.6), (BROWS, 0.5)]);
        }
        Watch::Gasp => {
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                p.hands[s] = Hand {
                    at: v(0.10 * k, 1.50, 0.16),
                    palm: v(-0.7 * k, 0.0, -0.7),
                    fingers: v(0.1 * k, 1.0, 0.0),
                    curl: 0.1,
                    elbow: v(0.4 * k, 0.0, 0.2),
                    ..default()
                };
            }
            p.chest.y = 6.0;
            p.face = face(&[(SURPRISE, 1.0), (JAW, 0.6)]);
        }
        Watch::Groan => {
            if kind < 3 {
                for s in 0..2 {
                    let k = if s == 0 { 1.0 } else { -1.0 };
                    p.hands[s] = Hand {
                        at: v(0.11 * k, 1.66, 0.03),
                        palm: v(-0.4 * k, -0.9, 0.0),
                        fingers: v(-0.7 * k, 0.4, -0.2),
                        curl: 0.2,
                        elbow: v(0.9 * k, 0.7, 0.3),
                        ..default()
                    };
                }
            }
            p.chest.y = 12.0;
            p.look = v(0.0, -0.4, 1.0);
            p.face = face(&[(SAD, 0.8), (FROWN, 0.6)]);
        }
        Watch::Point => {
            p.hands[1] =
                Hand { at: v(-0.18, 1.46, 0.58), palm: v(0.2, -0.9, 0.0), fingers: v(0.1, 0.2, 1.0), curl: 0.6, ..default() };
        }
    }
    p
}
