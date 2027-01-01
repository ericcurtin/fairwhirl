// SPDX-License-Identifier: Apache-2.0
//! The wrestler and the magician: their swings, tempers and tricks.

use super::{
    Actor, Who,
    act::{self, Manner, Thing},
    moves::*,
    rig::{Foot, Hand, Pose, play},
    style_b::eased,
};
use crate::{
    app::{Play, Profile, Round, Stage},
    fx::Bits,
    play::{Feeling, Game, Motion},
    ui::kit::hue,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;
use std::f32::consts::{PI, TAU};

fn open(at: Vec3, palm: Vec3, fingers: Vec3) -> Hand {
    Hand { at, palm, fingers, curl: 0.10, ..default() }
}

/// A turn of the whole body about one foot that stays where it is.
fn pivot(p: &mut Pose, foot: usize, stays: Vec3, yaw: f32) {
    p.root_yaw = yaw;
    let at = Quat::from_rotation_y(yaw.to_radians()) * p.feet[foot].at.with_y(0.0);
    p.root = (stays.with_y(0.0) - at).with_y(p.root.y);
}

/// The club turns about the fingers like a baton. `a` is the angle, about the way the person faces.
fn baton(p: &mut Pose, s: usize, at: Vec3, a: f32) {
    let k = if s == 0 { 1.0 } else { -1.0 };
    let dir = v(a.sin(), -a.cos(), 0.10).normalize();
    p.hands[0].lock = 0.0;
    p.hands[1].lock = 0.0;
    p.hands[s] = Hand {
        at,
        palm: v(-0.25 * k, 0.10, 1.0),
        fingers: v(-0.55 * k, 0.80 + 0.15 * (a * 2.0).sin(), 0.0),
        curl: 0.45 + 0.15 * a.sin(),
        ..default()
    };
    // In front of the hand, clear of the forearm.
    p.grip = at + v(0.0, 0.03, 0.08) - dir * 0.27;
    p.shaft = dir;
    p.club_face = v(a.cos(), a.sin(), 0.0);
}

/// The magician grows a little as the club goes back, or his long arms fold.
pub fn takeaway(st: &Stance, pull: f32, p: Pose) -> Pose {
    let k = smooth(pull / 0.14) * (1.0 - smooth((pull - 0.18) / 0.20));
    p.with(|p| p.hips.y += if st.style == SwingStyle::Flourish { 0.030 * k } else { 0.0 })
}

/// Pose for a moment of the swing and how fast to reach it.
pub fn swing(st: &Stance, m: Motion, t: f32) -> Option<(Pose, f32)> {
    match st.style {
        SwingStyle::Whirl => Some(whirl(st, m, t)),
        SwingStyle::Flourish => Some(flourish(st, m, t)),
        _ => None,
    }
}

// The wrestler.

/// Low and wide, ready to be charged at.
fn brace(st: &Stance, p: &mut Pose, k: f32) {
    let putt = st.club == Club::Putter;
    let wide = if putt { 0.05 } else { 0.03 };
    p.feet[0].at.x += wide * k;
    p.feet[1].at.x -= wide * k;
    p.feet[0].yaw += 4.0 * k;
    p.feet[1].yaw -= 6.0 * k;
    p.hips.y -= 0.015 * k;
}

fn whirl(st: &Stance, m: Motion, t: f32) -> (Pose, f32) {
    let putt = st.club == Club::Putter;
    let braced = |mut p: Pose, k: f32| {
        brace(st, &mut p, k);
        p
    };
    match m {
        Motion::Wait | Motion::Feel(..) => (corner(t), 8.0),
        Motion::Address => {
            // On her toes, never quite still.
            let (a, b) = ((t * 5.2).sin(), (t * 2.6).sin());
            let p = braced(st.address(), 1.0).with(|p| {
                p.hips.y += 0.012 * a.abs();
                p.hips.x += 0.020 * b;
                p.feet[0].heel += 7.0 * b.max(0.0);
                p.feet[1].heel += 7.0 * (-b).max(0.0);
                p.chest.z += 2.0 * b;
                p.face = face(&[(SMIRK, 0.8), (ANGRY, 0.25)]);
            });
            (p, 9.0)
        }
        Motion::Back(pull) if putt => (braced(st.back(pull), 1.0), 20.0),
        Motion::Flick(k, p) if putt => (braced(st.down(k * 0.8, p), 1.0), 55.0),
        Motion::Down(left, p) if putt => (braced(st.down(0.8 + 0.2 * (1.0 - left / 0.14).clamp(0.0, 1.0), p), 1.0), 70.0),
        Motion::Through(s, p) if putt => (braced(st.through(s, p), 1.0 - 0.5 * smooth((s - 0.9) / 0.6)), 60.0),
        Motion::Back(pull) => (braced(coil(st, pull), 1.0), 20.0),
        Motion::Flick(k, p) => (unwind(st, k * 0.8, p), 55.0),
        Motion::Down(left, p) => (unwind(st, 0.8 + 0.2 * (1.0 - left / 0.09).clamp(0.0, 1.0), p), 70.0),
        Motion::Through(s, p) => (round_she_goes(st, s, p), if s < 1.4 { 95.0 } else { 14.0 }),
    }
}

/// Turned further than is good for anybody, the front knee drawn up.
fn coil(st: &Stance, pull: f32) -> Pose {
    let k = smooth((pull - 0.45) / 0.55);
    st.back(pull).with(|p| {
        p.hip.x -= 12.0 * k;
        p.hips.x -= 0.035 * k;
        p.feet[0].at.y += 0.14 * k;
        p.feet[0].heel += 34.0 * k;
        p.grip += v(-0.02, 0.15, 0.03) * k;
        p.face[ANGRY] = 0.8 * k;
        p.face[JAW] = 0.25 * k;
    })
}

/// The front foot comes down hard, then everything else.
fn unwind(st: &Stance, k: f32, power: f32) -> Pose {
    let mut p = st.down(k, power);
    let up = smooth((power - 0.45) / 0.55) * (1.0 - smooth(k / 0.45));
    p.feet[0].at.y += 0.14 * up;
    p.feet[0].heel += 34.0 * up;
    p.face[ANGRY] = 0.9;
    p.face[JAW] = 0.6;
    brace(st, &mut p, 1.0);
    p
}

/// When she stops turning, seconds after the strike.
const TURNED: f32 = 0.98;

/// The blow carries her right round on the front foot. She lands facing the target.
fn round_she_goes(st: &Stance, t: f32, power: f32) -> Pose {
    let hit = unwind(st, 1.0, power);
    let stays = hit.feet[0].at;
    let shout = face(&[(LAUGH, 0.7), (JAW, 0.8), (ANGRY, 0.3)]);
    let out = hit.with(|p| {
        p.hip.x = 58.0;
        p.chest = v(48.0, 26.0, -12.0);
        p.grip = v(0.44, 0.96, 0.44);
        p.shaft = v(0.86, 0.06, 0.50).normalize();
        p.club_face = v(-0.45, 0.2, 0.86);
        p.feet[1].heel = 46.0;
        p.face = shout;
    });
    // The club flies round at arm's length, one knee up.
    let spin = out.with(|p| {
        p.hips = v(0.02, -0.03, 0.0);
        p.hip = v(26.0, 6.0, -5.0);
        p.chest = v(52.0, 8.0, -9.0);
        p.grip = v(0.38, 1.24, 0.42);
        p.shaft = v(0.80, 0.16, 0.58).normalize();
        p.feet[0] = Foot { at: v(0.06, 0.0, 0.05), yaw: 6.0, heel: 30.0 };
        p.feet[1] = Foot { at: v(-0.10, 0.30, 0.18), yaw: -10.0, heel: 36.0 };
        p.look = v(0.0, 0.05, 1.0);
    });
    let land = eased(
        hold_club().with(|p| {
            p.hips = v(0.0, -0.17, -0.03);
            p.hip = v(0.0, 14.0, 0.0);
            p.chest = v(12.0, 17.0, 0.0);
            p.feet =
                [Foot { at: v(0.27, 0.0, 0.16), yaw: 26.0, heel: 0.0 }, Foot { at: v(-0.27, 0.0, 0.02), yaw: -26.0, heel: 0.0 }];
            p.grip = v(0.46, 1.00, 0.16);
            p.shaft = v(0.72, 0.52, -0.40).normalize();
            p.hands[1] = fist(v(-0.40, 0.98, 0.30), v(0.0, 0.4, 0.9));
            p.look = v(0.0, 0.10, 1.0);
            p.face = face(&[(ANGRY, 0.4), (JAW, 0.5), (SMILE, 0.6)]);
        }),
        [-0.002, 0.008, 0.008, 0.044, -0.137, 0.171, -0.387, -0.020, -0.123, 0.010, -0.172, 0.158],
        [0.012, -0.006, 0.005, 0.068, -0.003, -0.106, -0.013, -0.009, -0.069, -0.143, 0.138, 0.182, -0.016],
    );
    let proud = eased(
        land.with(|p| {
            p.hips = v(0.0, -0.05, 0.0);
            p.hip.y = 2.0;
            p.chest = v(0.0, -5.0, 0.0);
            // Over the shoulder, and one fist for the ball.
            p.grip = v(0.26, 1.16, 0.24);
            p.shaft = v(0.24, 0.62, -0.74).normalize();
            p.hands[1] = fist(v(-0.36, 1.74, 0.10), v(-0.05, 1.0, 0.0));
            p.face = face(&[(SMILE, 1.0), (SMIRK, 0.4)]);
        }),
        [0.004, 0.0, 0.013, 0.150, 0.027, 0.532, -0.842, -0.024, -0.069, -0.197, -0.339, 0.314],
        [0.013, -0.011, 0.058, 0.0, 0.0, 0.0, 0.030, 0.022, 0.080, -0.171, -0.071, -0.139, -0.014],
    );
    let keys = [
        (0.0, hit),
        (0.09, out),
        (0.30, spin),
        (0.74, spin),
        (TURNED, land),
        (1.18, land),
        (1.50, proud),
        (2.6, proud),
        (3.4, corner(0.0)),
    ];
    let mut p = play(&keys, t);
    let turn = ((t - 0.06) / (TURNED - 0.06)).clamp(0.0, 1.0);
    // Fast at once, slower towards the end.
    let turn = 1.0 - (1.0 - turn).powf(1.7);
    let hop = ((t - 0.62) / (TURNED - 0.62)).clamp(0.0, 1.0);
    p.root.y = 0.13 * (hop * PI).sin();
    pivot(&mut p, 0, stays, 432.0 * turn);
    p
}

/// In her corner between the rounds: fists on the hips, a roll of the neck.
fn corner(t: f32) -> Pose {
    let sway = (t * 0.7).sin();
    let u = t.rem_euclid(7.0);
    let roll = smooth(u / 0.4) * smooth((2.4 - u) / 0.5);
    eased(
        hold_club().with(|p| {
            p.feet =
                [Foot { at: v(0.21, 0.0, 0.12), yaw: 24.0, heel: 0.0 }, Foot { at: v(-0.21, 0.0, 0.08), yaw: -24.0, heel: 0.0 }];
            p.hips = v(0.022 * sway, -0.035, 0.0);
            p.hip.z = 2.2 * sway;
            p.chest = v(4.0 * sway, -5.0 + 1.5 * (t * 1.5).sin(), 0.0);
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.095, 0.0, -0.02);
            p.hands[1].curl = 0.85;
            p.grip = v(0.36, 0.98, 0.14);
            p.shaft = v(0.36, -0.82, 0.44).normalize();
            p.tilt = 17.0 * roll * (u * 2.6).cos();
            p.look = v(0.18 * (t * 0.4).sin(), 0.02 - 0.12 * roll * (u * 2.6).sin().abs(), 1.0);
            p.face = face(&[(SMIRK, 0.6), (SMILE, 0.4)]);
        }),
        [0.0; 12],
        [0.0, 0.0, 0.0, -0.005, -0.002, 0.0, -0.002, -0.006, 0.003, 0.005, 0.008, 0.021, 0.001],
    )
}

/// Both arms up and bent, everything tight.
fn flex(k: f32) -> Pose {
    eased(
        corner(0.0).with(|p| {
            p.hips = v(0.0, -0.07 - 0.02 * k, 0.0);
            p.chest = v(0.0, -7.0 + 5.0 * k, 0.0);
            p.hands[1] = fist(v(-0.44, 1.62 + 0.03 * k, -0.01), v(0.35, 1.0, 0.0));
            p.hands[1].palm = v(1.0, 0.0, -0.35);
            p.hands[1].elbow = v(-1.6, 0.9, 0.5);
            // The club leaves the other fist outwards, as far up as a wrist goes.
            p.hands[0].elbow = v(1.6, 0.9, 0.5);
            p.grip = v(0.40, 1.60 + 0.03 * k, 0.04);
            p.shaft = v(0.76, 0.64, 0.08).normalize();
            p.club_face = v(-0.10, 0.0, 1.0);
            p.face = face(&[(ANGRY, 0.1), (JAW, 0.3), (SMILE, 0.9)]);
            p.look = v(0.0, 0.08, 1.0);
        }),
        [-0.043, -0.089, 0.101, -0.427, 0.328, -0.301, -0.029, -0.041, 0.185, -0.340, -0.777, 0.160],
        [-0.007, 0.013, 0.011, -0.018, 0.009, 0.045, -0.012, 0.031, -0.010, 0.020, -0.401, -0.351, 0.002],
    )
}

/// Half way from the cane to the fist in the air: the club points away from her.
fn round_outside() -> Pose {
    eased(
        corner(0.0).mix(&flex(-0.6), 0.5).with(|p| {
            p.grip = v(0.52, 1.20, 0.26);
            p.shaft = v(0.90, 0.05, 0.42).normalize();
        }),
        [0.021, -0.033, 0.009, -0.174, 0.247, 0.115, -0.533, -0.102, -1.884, 0.488, -0.046, 0.632],
        [0.009, -0.024, 0.081, -0.012, 0.003, 0.009, 0.124, 0.025, -0.061, -0.268, -0.237, 0.661, 0.083],
    )
}

/// A flex, a kiss for the right arm, and a wink.
fn guns(t: f32) -> Pose {
    let kiss = eased(
        flex(1.0).with(|p| {
            p.chest = v(-16.0, 0.0, 6.0);
            p.look = v(-0.95, 0.10, 0.55);
            p.tilt = 10.0;
            p.face = face(&[(SMIRK, 0.6), (0, 1.0), (1, 1.0)]);
        }),
        [-0.003, -0.004, -0.003, -0.010, 0.002, 0.028, -0.209, 0.019, 0.072, -0.011, -0.069, -0.033],
        [0.001, -0.004, 0.003, -0.025, -0.039, -0.005, -0.023, -0.025, 0.019, -0.016, 0.001, -0.082, -0.005],
    );
    let wink = flex(0.4).with(|p| p.face = face(&[(SMILE, 1.0), (1, 1.0), (JAW, 0.2)]));
    let keys = [
        (0.0, corner(0.0)),
        (0.20, round_outside()),
        (0.40, flex(-0.3)),
        (0.58, flex(1.0)),
        (0.80, flex(0.2)),
        (1.00, flex(1.0)),
        (1.35, kiss),
        (1.75, kiss),
        (2.10, wink),
        (2.50, wink),
        (2.90, round_outside()),
        (3.40, corner(0.0)),
        (9.0, corner(0.0)),
    ];
    play(&keys, t)
}

/// Height of the rope she stands on.
const ROPE: f32 = 0.58;
/// She leaves the ropes, in the record and after a very good shot.
const LEAP: f32 = 1.75;
const HOP: f32 = 2.93;
/// From the turf up to the ropes she also goes a step forwards.
const STEP: f32 = 0.22;

/// How far her ring corner is out of the ground.
fn risen(f: Feeling, t: f32) -> f32 {
    let off = match f {
        Feeling::Record => LEAP,
        Feeling::Thrilled => HOP,
        _ => return 0.0,
    };
    let k = (t / 0.30).clamp(0.0, 1.0);
    (smooth(k) + 0.25 * (k * PI).sin() * k) * smooth((off + 0.32 - t) / 0.26)
}

/// Hand on the post, up two ropes, and there she stands. `t` 0 to 1.
fn climb(t: f32) -> Pose {
    let base = corner(0.0).with(|p| {
        p.face = face(&[(ANGRY, 0.4), (SMILE, 0.6)]);
        p.look = v(0.0, 0.25, 1.0);
    });
    let step = |n: f32, up: usize| {
        eased(
            base.with(|p| {
                p.root = v(0.0, ROPE, STEP) * n;
                p.hips = v(0.0, -0.10, 0.02);
                p.chest = v(0.0, 24.0, if up == 0 { -6.0 } else { 6.0 });
                p.hip.y = 14.0;
                p.feet[up] = Foot { at: v(if up == 0 { 0.17 } else { -0.17 }, 0.29, 0.20), yaw: 0.0, heel: 10.0 };
                p.feet[1 - up] = Foot { at: v(if up == 0 { -0.16 } else { 0.16 }, 0.0, 0.02), yaw: 0.0, heel: 34.0 };
                p.hands[1] = fist(v(-0.26, 1.22 - 0.18 * n, 0.42), v(0.2, 0.2, 1.0));
                p.hands[1].palm = v(0.2, -1.0, 0.0);
                p.grip = v(0.34, 1.24, 0.30);
                p.shaft = v(0.35, 0.78, 0.30).normalize();
            }),
            [-0.087, 0.016, -0.028, -0.066, -0.338, 0.065, -0.378, 0.130, -0.293, -0.773, -1.172, -1.173],
            [0.014, -0.025, -0.042, -0.480, -0.207, -0.074, -0.190, -0.050, -0.246, 0.409, 1.407, -0.014, 0.211],
        )
    };
    let up = eased(
        base.with(|p| {
            p.root = v(0.0, ROPE, STEP);
            p.hips = v(0.0, -0.16, -0.02);
            p.hip.y = 12.0;
            p.chest = v(0.0, 16.0, 0.0);
            p.feet = [
                Foot { at: v(0.20, 0.0, 0.08), yaw: 20.0, heel: 16.0 },
                Foot { at: v(-0.20, 0.0, 0.08), yaw: -20.0, heel: 16.0 },
            ];
            p.hands[1] = open(v(-0.62, 1.10, 0.16), v(0.0, -1.0, 0.0), v(-1.0, 0.1, 0.2));
            p.grip = v(0.52, 1.14, 0.20);
            p.shaft = v(0.95, 0.12, 0.20).normalize();
        }),
        [0.048, -0.153, -0.012, -0.655, 0.643, -0.311, 0.408, 0.007, -0.111, -0.311, -0.830, 0.245],
        [-0.045, 0.006, 0.040, -0.059, 0.070, 0.154, 0.010, 0.427, -0.116, 0.526, 0.629, 0.008, 0.048],
    );
    play(&[(0.0, base), (0.28, step(0.0, 0)), (0.52, step(0.48, 1)), (0.78, step(0.80, 0)), (1.0, up)], t)
}

/// Up there with both arms to the crowd.
fn on_the_ropes(sway: f32) -> Pose {
    eased(
        climb(1.0).with(|p| {
            p.hips = v(0.03 * sway, -0.03, 0.0);
            p.hip = v(0.0, 0.0, 3.0 * sway);
            p.chest = v(10.0 * sway, -12.0, 4.0 * sway);
            p.look = v(0.25 * sway, 0.22, 1.0);
            p.hands[1] = fist(v(-0.40, 1.80, 0.06), v(-0.15, 1.0, 0.0));
            p.grip = v(0.38, 1.66, 0.06);
            p.shaft = v(0.74, 0.67, 0.06).normalize();
            p.club_face = v(-0.10, 0.0, 1.0);
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.9), (BROWS, 0.4)]);
        }),
        [0.089, -0.026, -0.038, -0.732, 0.798, 0.563, 0.806, -0.130, -0.202, -0.061, 0.515, 0.554],
        [-0.018, -0.028, 0.026, 0.225, -0.001, -0.028, -0.195, 0.274, 0.293, 0.394, -1.023, 0.720, 0.003],
    )
}

fn landed() -> Pose {
    eased(
        corner(0.0).with(|p| {
            p.hips = v(0.0, -0.36, -0.06);
            p.hip.y = 24.0;
            p.chest = v(0.0, 34.0, 0.0);
            p.feet =
                [Foot { at: v(0.28, 0.0, 0.20), yaw: 30.0, heel: 0.0 }, Foot { at: v(-0.28, 0.0, 0.04), yaw: -30.0, heel: 14.0 }];
            p.hands[1] = fist(v(-0.10, 0.12, 0.44), v(0.0, -0.4, 1.0));
            p.hands[1].palm = v(0.0, -1.0, -0.2);
            p.grip = v(0.62, 0.92, 0.0);
            p.shaft = v(0.80, 0.50, -0.30).normalize();
            p.look = v(0.0, 0.0, 1.0);
            p.face = face(&[(ANGRY, 0.7), (JAW, 0.3)]);
        }),
        [0.143, 0.035, 0.038, -0.016, -0.173, -0.090, -1.441, -0.584, -2.255, -3.584, -0.474, 0.595],
        [-0.095, 0.010, 0.075, -0.497, 0.111, 0.172, 0.405, -0.049, -0.233, 0.063, -0.499, 0.090, 0.114],
    )
}

/// Just above the turf: the fist goes down in front of the knees.
fn diving() -> Pose {
    eased(
        landed().with(|p| {
            p.hips.y = -0.20;
            p.chest = v(0.0, 26.0, 0.0);
            p.feet = [
                Foot { at: v(0.22, 0.12, 0.21), yaw: 15.0, heel: 20.0 },
                Foot { at: v(-0.22, 0.14, 0.07), yaw: -15.0, heel: 26.0 },
            ];
            p.hands[1] = fist(v(-0.12, 0.72, 0.60), v(0.0, 0.1, 1.0));
            p.hands[1].palm = v(0.0, -1.0, 0.0);
            p.grip = v(0.60, 1.12, 0.16);
            p.shaft = v(0.84, 0.50, -0.10).normalize();
        }),
        [0.046, -0.009, -0.017, -0.079, 0.051, 0.134, 0.466, 0.314, 0.967, 0.398, -0.370, 0.044],
        [0.0, 0.0, 0.0, 0.067, -0.159, 0.072, 0.0, 0.0, 0.0, -0.015, -0.149, 0.154, 0.0],
    )
}

/// Half way up again, both hands well clear of the knees.
fn rising() -> Pose {
    eased(
        landed().mix(&flex(0.0), 0.45).with(|p| {
            p.hands[1] = fist(v(-0.50, 0.98, 0.34), v(-0.1, 0.5, 0.9));
            p.grip = v(0.60, 1.10, 0.20);
            p.shaft = v(0.90, 0.40, 0.10).normalize();
        }),
        [0.043, -0.031, 0.007, -0.208, 0.238, 0.122, -0.717, -0.420, 1.279, -0.407, -0.452, 0.582],
        [0.0; 13],
    )
}

/// The top rope, a roar in every direction, and down again.
fn top_rope(t: f32) -> Pose {
    const UP: f32 = 1.15;
    if t < UP {
        return climb(t / UP);
    }
    let u = t - UP;
    let keys = [
        (0.0, climb(1.0)),
        (0.28, on_the_ropes(0.0)),
        (0.60, on_the_ropes(1.0)),
        (0.95, on_the_ropes(-1.0)),
        (1.30, on_the_ropes(1.0)),
        (1.60, on_the_ropes(0.0)),
        (1.78, on_the_ropes(0.0).with(|p| p.root.y += 0.16)),
        (1.92, diving().with(|p| p.root.y = 0.40)),
        (2.02, landed()),
        (2.22, landed()),
        (2.42, rising()),
        (2.60, flex(0.4)),
        (9.0, flex(0.0)),
    ];
    play(&keys, u)
}

/// The main event: up the ropes, a full turn in the air, and the arms of a champion.
fn main_event(t: f32) -> Pose {
    if t < LEAP {
        let u = t / 0.95;
        return if u < 1.0 { climb(u) } else { climb(1.0).mix(&on_the_ropes(0.0), smooth((t - 0.95) / 0.3)) };
    }
    let u = t - LEAP;
    const AIR: f32 = 0.62;
    if u < AIR {
        let k = u / AIR;
        let tuck = eased(
            on_the_ropes(0.0).with(|p| {
                p.hips.y = -0.02;
                p.chest = v(0.0, 20.0, 0.0);
                p.feet = [
                    Foot { at: v(0.12, 0.34, 0.24), yaw: 0.0, heel: 30.0 },
                    Foot { at: v(-0.12, 0.40, 0.14), yaw: 0.0, heel: 40.0 },
                ];
                p.hands[1] = fist(v(-0.24, 1.30, 0.30), v(0.3, 0.8, 0.3));
                p.grip = v(0.34, 1.22, 0.30);
                p.shaft = v(0.50, 0.80, 0.10).normalize();
            }),
            [0.038, 0.033, 0.012, 0.049, -0.020, 0.221, -0.289, 0.016, -0.085, -0.236, -0.075, 0.396],
            [0.003, -0.003, -0.023, -0.099, -0.070, -0.065, 0.017, 0.059, 0.058, -0.157, 0.029, -0.036, -0.018],
        );
        let mut p = play(&[(0.0, on_the_ropes(0.0)), (0.35, tuck), (0.60, tuck), (0.84, diving()), (1.0, landed())], k);
        p.root.y = ROPE * (1.0 - k) + 1.55 * k * (1.0 - k);
        p.root_yaw = 360.0 * smooth(k);
        return p;
    }
    let w = u - AIR;
    let round = |k: f32, yaw: f32| {
        flex(k).with(|p| {
            p.root_yaw = yaw;
            p.face = face(&[(LAUGH, 0.9), (JAW, 0.7), (ANGRY, 0.2)]);
        })
    };
    let keys = [
        (0.0, landed()),
        (0.32, landed()),
        (0.52, rising()),
        (0.72, round(-0.6, 0.0)),
        (0.88, round(1.0, 0.0)),
        (1.20, round(0.0, 26.0)),
        (1.38, round(1.0, 26.0)),
        (1.70, round(0.0, -20.0)),
        (1.88, round(1.0, -20.0)),
        (2.40, round(0.3, 0.0)),
        (9.0, round(0.0, 0.0)),
    ];
    play(&keys, w)
}

/// Three on the turf with a flat hand. The ball stays down.
fn three_count(t: f32) -> Pose {
    let base = corner(0.0).with(|p| p.face = face(&[(ANGRY, 0.9), (JAW, 0.4)]));
    let knees = |arm: f32| {
        base.with(|p| {
            p.hips = v(0.0, -0.50, -0.16);
            p.hip = v(0.0, 30.0, 0.0);
            p.chest = v(-10.0 * arm, 52.0 - 26.0 * arm, 0.0);
            p.feet = [
                Foot { at: v(0.20, 0.03, -0.44), yaw: 8.0, heel: 84.0 },
                Foot { at: v(-0.20, 0.03, -0.44), yaw: -8.0, heel: 84.0 },
            ];
            p.hands[0].lock = 0.0;
            p.hands[0] = open(v(0.30, 0.07, 0.36), v(0.0, -1.0, 0.0), v(0.2, 0.0, 1.0));
            p.hands[1] = open(v(-0.16, 0.05 + 1.05 * arm, 0.48 - 0.06 * arm), v(0.0, -1.0, 0.15 * arm), v(0.1, 0.35 * arm, 1.0));
            p.grip = v(0.52, 0.04, -0.20);
            p.shaft = v(0.30, -0.02, 0.95);
            p.look = v(0.05, -0.62 + 0.35 * arm, 0.8);
            p.face = face(&[(ANGRY, 1.0), (JAW, 0.9 - 0.6 * arm), (SAD, 0.3)]);
        })
    };
    // Only two, she tells whoever counts.
    let two = eased(
        knees(0.0).with(|p| {
            p.hip.y = 4.0;
            p.chest = v(12.0, -6.0, 0.0);
            p.hands[0] = open(v(0.34, 0.86, 0.26), v(0.0, 1.0, 0.0), v(0.5, 0.1, 0.8));
            p.hands[1] =
                Hand { at: v(-0.34, 1.10, 0.34), palm: v(0.0, 0.0, 1.0), fingers: v(0.0, 1.0, 0.1), curl: 0.42, ..default() };
            p.look = v(0.10, 0.25, 1.0);
            p.tilt = 9.0;
            p.face = face(&[(SAD, 0.8), (JAW, 0.7), (BROWS, 0.8)]);
        }),
        [-0.087, 0.249, 0.026, -0.508, -0.235, -0.921, -0.821, -0.459, -0.566, 1.377, 0.739, -0.801],
        [0.001, -0.003, 0.001, -0.019, 0.011, -0.027, 0.001, -0.007, -0.003, 0.115, 0.033, 0.049, 0.004],
    );
    let up = base.mix(&two, 0.5).with(|p| {
        p.hands[1] = open(v(-0.46, 1.06, 0.30), v(0.3, -0.5, 0.8), v(-0.2, 0.6, 0.8));
        p.grip = v(0.50, 1.06, 0.24);
        p.shaft = v(0.80, -0.20, 0.50).normalize();
    });
    let mut keys = vec![(0.0, base), (0.42, knees(0.75))];
    for i in 0..3 {
        let at = 0.62 + i as f32 * 0.52;
        keys.extend([(at, knees(1.0)), (at + 0.15, knees(0.0)), (at + 0.26, knees(0.0))]);
    }
    keys.extend([(2.35, two), (3.2, two), (3.6, up), (4.0, base), (9.0, base)]);
    play(&keys, t)
}

/// When something of hers hits the turf.
fn thuds(f: Feeling) -> &'static [f32] {
    match f {
        Feeling::Record => &[2.37],
        Feeling::Thrilled => &[3.15],
        Feeling::Furious => &[0.77, 1.29, 1.81],
        Feeling::Cross => &[0.44, 0.80],
        _ => &[],
    }
}

/// Stamps, tears at the air, and asks for the referee.
fn protest(t: f32) -> Pose {
    let base = corner(0.0).with(|p| p.face = face(&[(ANGRY, 0.9), (FROWN, 0.5)]));
    let up = base.with(|p| {
        p.feet[1] = Foot { at: v(-0.20, 0.26, 0.24), yaw: -10.0, heel: 0.0 };
        p.hips = v(0.05, -0.04, 0.0);
        p.chest = v(0.0, -6.0, -6.0);
        p.hands[1] = fist(v(-0.40, 1.24, 0.24), v(0.0, 0.8, 0.5));
        p.face[JAW] = 0.6;
    });
    let down = base.with(|p| {
        p.feet[1] = Foot { at: v(-0.22, 0.0, 0.20), yaw: -14.0, heel: 0.0 };
        p.hips.y = -0.10;
        p.chest = v(0.0, 22.0, 0.0);
        p.hands[1] = fist(v(-0.34, 0.88, 0.30), v(0.0, -0.1, 1.0));
        p.face[JAW] = 0.9;
    });
    // Pointing: that was a foul.
    let foul = |k: f32| {
        eased(
            base.with(|p| {
                p.chest = v(24.0, 6.0, 0.0);
                p.hands[1] = Hand {
                    at: v(0.02, 1.34 + 0.04 * k, 0.60),
                    palm: v(0.3, -0.9, 0.0),
                    fingers: v(0.35, 0.05 + 0.25 * k, 1.0),
                    curl: 0.55,
                    ..default()
                };
                p.look = v(0.45, 0.05, 0.9);
                p.tilt = -8.0 * k;
                p.face = face(&[(ANGRY, 0.7), (JAW, 0.5 + 0.4 * k), (BROWS, 0.5)]);
            }),
            [0.032, -0.049, 0.0, -0.344, -0.008, 0.228, -0.765, -0.547, -0.572, 0.113, 0.302, -0.393],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.053, -0.021, 0.007, 0.0],
        )
    };
    let done = eased(
        base.with(|p| {
            p.look = v(-0.45, 0.20, 0.8);
            p.face = face(&[(FROWN, 0.9), (0, 0.5), (1, 0.5)]);
        }),
        [0.002, -0.008, 0.006, 0.043, 0.003, 0.035, 0.021, 0.237, -0.168, -0.015, -0.086, -0.091],
        [-0.002, 0.002, -0.002, 0.049, 0.013, -0.018, -0.043, -0.010, -0.022, 0.034, -0.015, 0.014, -0.001],
    );
    let keys = [
        (0.0, base),
        (0.30, up),
        (0.44, down),
        (0.66, up),
        (0.80, down),
        (1.05, down),
        (1.35, foul(0.0)),
        (1.55, foul(1.0)),
        (1.75, foul(0.0)),
        (1.95, foul(1.0)),
        (2.3, foul(0.0)),
        (2.8, done),
        (9.0, done),
    ];
    play(&keys, t)
}

/// Flicks something off her shoulder. Next.
fn dust(t: f32) -> Pose {
    let brush = |x: f32| {
        eased(
            corner(0.0).with(|p| {
                p.hands[1] = open(v(0.13 + 0.07 * x, 1.41 + 0.02 * x, 0.295 + 0.01 * x), v(0.5, -0.4, -0.7), v(0.8, 0.45, 0.1));
                p.chest = v(-10.0, -3.0, 0.0);
                p.look = v(0.45, -0.10, 0.9);
                p.tilt = -8.0;
                p.face = face(&[(SMIRK, 0.8), (SMILE, 0.4), (BROWS, 0.4)]);
            }),
            [0.007, 0.007, -0.004, -0.011, -0.053, -0.046, -0.052, 0.054, -0.115, -0.027, 0.004, -0.099],
            [-0.051, 0.017, 0.031, 0.050, 0.183, -0.152, -0.157, -0.106, -0.046, -0.074, -0.042, -0.114, -0.037],
        )
    };
    let past = corner(0.0).with(|p| {
        p.hands[1] = open(v(-0.29, 1.20, 0.27), v(0.9, 0.0, -0.4), v(0.15, 0.85, 0.35));
    });
    let keys = [
        (0.0, corner(0.0)),
        (0.24, past),
        (0.45, brush(-1.0)),
        (0.62, brush(1.0)),
        (0.80, brush(-1.0)),
        (0.98, brush(1.0)),
        (1.28, past),
        (1.6, corner(0.0)),
        (9.0, corner(0.0)),
    ];
    play(&keys, t)
}

/// Before the first shot of a hole: a knock on the chest, and a finger for the flag. She faces across the line.
pub fn call_out(t: f32) -> Pose {
    // Two knocks on the star on her chest.
    let pound = |k: f32| {
        eased(
            corner(0.0).with(|p| {
                p.hands[1] = fist(v(-0.05 - 0.16 * k, 1.27, 0.27 + 0.13 * k), v(0.7, 0.6, 0.0));
                p.chest = v(3.0 * k, -4.0 - 4.0 * k, 0.0);
                p.look = v(0.75, 0.0, 0.7);
                p.face = face(&[(SMIRK, 0.9), (SMILE, 0.4)]);
            }),
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.005, -0.027, -0.168],
            [0.006, -0.009, -0.003, 0.050, 0.112, 0.106, 0.005, 0.033, -0.071, 0.294, -0.124, 0.175, 0.002],
        )
    };
    let you = eased(
        corner(0.0).with(|p| {
            p.chest = v(36.0, -2.0, 0.0);
            p.hip.x = 20.0;
            p.hands[1] =
                Hand { at: v(0.50, 1.40, 0.42), palm: v(0.3, -0.9, -0.2), fingers: v(1.0, 0.05, 0.15), curl: 0.55, ..default() };
            p.look = v(1.0, 0.02, 0.15);
            p.face = face(&[(SMILE, 0.9), (JAW, 0.35)]);
        }),
        [-0.004, -0.003, -0.021, 0.004, 0.048, 0.273, -0.364, -0.580, -0.054, 0.089, -0.015, -0.123],
        [-0.008, 0.006, 0.002, -0.057, 0.058, -0.088, -0.058, -0.051, 0.016, -0.406, 0.172, 0.317, -0.043],
    );
    // The arm goes round in front of her.
    let across = you.with(|p| {
        p.chest.x = 18.0;
        p.hip.x = 10.0;
        p.hands[1].at = v(0.16, 1.32, 0.50);
    });
    let keys = [
        (0.0, pound(1.0)),
        (0.25, pound(1.0)),
        (0.38, pound(0.0)),
        (0.66, pound(1.0)),
        (0.78, pound(0.0)),
        (0.98, across),
        (1.22, you),
        (1.80, you),
    ];
    play(&keys, t)
}

// The magician.

fn stage() -> Pose {
    eased(
        hold_club().with(|p| {
            // Heels together, chest out. The club is a cane.
            p.feet = [
                Foot { at: v(0.075, 0.0, 0.15), yaw: 24.0, heel: 0.0 },
                Foot { at: v(-0.075, 0.0, 0.05), yaw: -20.0, heel: 0.0 },
            ];
            p.hips = v(-0.02, 0.004, 0.0);
            p.chest = v(0.0, -4.0, 1.5);
            p.grip = v(0.29, 1.00, 0.24);
            p.shaft = v(0.34, -0.87, 0.36).normalize();
            p.look = v(0.0, 0.06, 1.0);
            p.face = face(&[(SMIRK, 0.5), (BROWS, 0.25)]);
        }),
        [0.0, 0.0, 0.0, 0.239, 0.264, 0.133, 0.0, 0.0, 0.0, -0.136, 0.075, 0.085],
        [0.0; 13],
    )
}

/// The club is where the hand will close round it.
fn loose(p: Pose) -> Pose {
    p.with(|p| {
        p.hands[0].lock = 0.0;
        p.hands[0].at = p.grip + p.shaft.normalize() * 0.07;
        p.hands[0].palm = v(-0.9, 0.0, 0.4);
        p.hands[0].fingers = v(0.3, -0.7, 0.6);
        p.hands[0].curl = 0.7;
    })
}

/// A hand that shows it holds nothing.
fn empty(at: Vec3) -> Hand {
    open(at, v(0.05, 0.35, 1.0), v(-0.55, 0.80, 0.15))
}

fn flourish(st: &Stance, m: Motion, t: f32) -> (Pose, f32) {
    let putt = st.club == Club::Putter;
    match m {
        Motion::Wait | Motion::Feel(..) => (patter(t), 8.0),
        Motion::Address => {
            let tap = (t * 0.9).fract();
            let p = st.address().with(|p| {
                if !putt {
                    // Two taps on the turf, like a wand on a hat.
                    let k = 0.5 - 0.5 * (tap.min(0.52) / 0.26 * TAU).cos();
                    p.grip.y += 0.024 * k;
                }
                p.face = face(&[(SMIRK, 0.5), (BROWS, 0.3)]);
            });
            (p, 9.0)
        }
        Motion::Back(pull) => (st.back(pull).with(|p| high(p, pull, putt)), 20.0),
        Motion::Flick(k, p) => (st.down(k * 0.8, p).with(|q| high(q, p * (1.0 - k), putt)), 55.0),
        Motion::Down(left, p) => {
            let long = if putt { 0.14 } else { 0.09 };
            (st.down(0.8 + 0.2 * (1.0 - left / long).clamp(0.0, 1.0), p), 70.0)
        }
        // The club comes up with him, he is too tall to leave it down there.
        Motion::Through(s, p) if putt => (st.through(s, p).with(|p| p.grip.y += 0.09 * smooth((s - 0.3) / 0.5)), 60.0),
        Motion::Through(s, p) => (curtain(st, s, p), if s < 1.9 { 90.0 } else { 14.0 }),
    }
}

/// Hands high at the top, and one raised eyebrow.
fn high(p: &mut Pose, pull: f32, putt: bool) {
    let k = if putt { 0.0 } else { smooth((pull - 0.4) / 0.6) };
    p.grip += v(0.03, 0.09, 0.02) * k;
    p.chest.y -= 5.0 * k;
    p.hips.y += 0.02 * k;
    p.feet[0].heel += 12.0 * k;
    p.face[BROWS] = 0.5;
    p.face[SMIRK] = 0.4;
}

/// Hands high over the front shoulder, the club well clear of the back.
fn tall_finish(st: &Stance, t: f32, power: f32) -> Pose {
    let k = smooth((t - 0.12) / 0.22);
    st.through(t * 1.12, power.max(0.8)).with(|p| {
        p.grip += v(0.11, 0.16, 0.20) * k;
        // Only once the club is on its way up: before that it would turn over.
        let k = k * smooth((p.shaft.y + 0.1) / 0.6);
        p.shaft = (p.shaft + v(0.0, 0.75, -0.15) * k).normalize();
        p.face = face(&[(SMIRK, 0.6), (BROWS, 0.6)]);
    })
}

/// High finish, the club spun down into a cane, and a bow to the front row.
fn curtain(st: &Stance, t: f32, power: f32) -> Pose {
    const FREE: f32 = 0.42;
    const CAUGHT: f32 = 1.38;
    let p = power.clamp(0.4, 1.0);
    if t < FREE {
        return tall_finish(st, t, p);
    }
    let done = tall_finish(st, FREE, p);
    // Towards the target, one arm out for balance.
    let turned = eased(
        stage().with(|p| {
            p.hips = v(0.08, 0.01, 0.0);
            p.root_yaw = 62.0;
            p.root = v(0.06, 0.0, 0.0);
            p.feet[1].heel = 40.0;
            p.feet[1].at = v(-0.10, 0.0, -0.10);
            p.chest = v(-8.0, -7.0, -3.0);
            p.hands[1] = empty(v(-0.62, 1.42, 0.10));
            p.look = v(0.35, 0.18, 0.9);
        }),
        [0.035, -0.032, -0.045, 0.043, 0.063, 0.028, 0.172, -0.003, 0.003, 0.418, 0.036, 0.143],
        [0.0, 0.001, -0.002, -0.019, -0.025, -0.001, -0.010, 0.0, -0.002, -0.008, -0.039, -0.017, 0.0],
    );
    let k = ((t - FREE) / (CAUGHT - FREE)).clamp(0.0, 1.0);
    let spin = turned.with(|p| {
        let hand = v(0.42 - 0.12 * k, 1.42 - 0.36 * k, 0.40);
        baton(p, 0, hand, 2.6 + (TAU * 3.0 + 0.4 - 2.6) * (1.0 - (1.0 - k).powf(1.4)));
        p.hands[1] = empty(v(-0.62, 1.42 + 0.10 * (k * PI).sin(), 0.10));
    });
    if t < CAUGHT {
        // The club comes back over the head, never through him.
        let over = eased(
            done.mix(&turned, 0.45).with(|p| {
                p.hands[1] = empty(v(-0.40, 1.40, 0.26));
                p.grip = v(0.36, 1.62, 0.36);
                p.shaft = v(0.10, 0.92, -0.38).normalize();
            }),
            [0.0, 0.0, 0.0, -0.016, 0.019, -0.002, 0.0, 0.0, 0.0, -0.041, -0.033, -0.040],
            [0.001, -0.001, 0.001, 0.0, 0.0, 0.0, 0.0, -0.029, -0.010, 0.027, 0.044, 0.044, 0.0],
        );
        let spun = over.mix(&spin, smooth((t - FREE - 0.14) / 0.14));
        return done.mix(&spun, smooth((t - FREE) / 0.14));
    }
    let bow = eased(
        turned.with(|p| {
            p.feet =
                [Foot { at: v(0.09, 0.0, 0.26), yaw: 10.0, heel: 0.0 }, Foot { at: v(-0.10, 0.0, -0.10), yaw: -24.0, heel: 0.0 }];
            p.hips = v(0.0, -0.09, -0.12);
            p.hip.y = 30.0;
            p.chest = v(0.0, 62.0, 0.0);
            p.look = v(0.0, -0.45, 1.0);
            p.grip = v(0.38, 0.96, 0.36);
            p.shaft = v(0.36, -0.84, 0.40).normalize();
            p.hands[1] = open(v(-0.66, 1.06, -0.05), v(0.0, 0.4, 1.0), v(-0.95, 0.35, 0.1));
            p.face = face(&[(SMILE, 0.6), (0, 0.8), (1, 0.8)]);
        }),
        [0.040, -0.038, -0.004, -0.317, 0.358, 0.150, 0.057, -0.193, -0.195, -0.102, -0.147, -0.290],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.017, 0.014, -0.021, 0.023, -0.028, 0.083, 0.002],
    );
    let cane = turned.with(|p| {
        p.feet[1].heel = 10.0;
        p.face = face(&[(SMIRK, 0.8), (BROWS, 0.6)]);
    });
    play(
        &[
            (CAUGHT, spin),
            (CAUGHT + 0.22, loose(cane)),
            (CAUGHT + 0.34, cane),
            (2.10, bow),
            (2.75, bow),
            (3.3, cane),
            (9.0, cane),
        ],
        t,
    )
}

/// Small talk with the hands while he waits.
fn patter(t: f32) -> Pose {
    let u = t.rem_euclid(9.0);
    let twist = |k: f32| {
        // A point of the moustache between finger and thumb.
        stage().with(|p| {
            p.hands[1] = Hand {
                at: v(-0.135 - 0.02 * k, 1.555 + 0.012 * k, 0.215),
                palm: v(0.75, 0.0, -0.65),
                fingers: v(0.35, 0.75, -0.10),
                curl: 0.62,
                elbow: v(-0.7, 0.2, 0.1),
                ..default()
            };
            p.tilt = 5.0;
            p.look = v(-0.12, 0.08, 1.0);
            p.face = face(&[(SMIRK, 0.8), (BROWS, 0.7)]);
        })
    };
    let rest = stage().with(|p| {
        p.hands[1] =
            Hand { at: v(-0.34, 1.12, 0.26), palm: v(0.5, 0.6, 0.4), fingers: v(0.35, 0.1, 0.9), curl: 0.35, ..default() };
        p.hips.x += 0.012 * (t * 0.6).sin();
        p.chest.x = 6.0 * (t * 0.4).sin();
        p.look = v(0.25 * (t * 0.33).sin(), 0.05, 1.0);
    });
    let keys = [
        (0.0, rest),
        (1.9, rest),
        (3.0, twist(0.0)),
        (3.2, twist(1.0)),
        (3.4, twist(-1.0)),
        (3.6, twist(1.0)),
        (3.8, twist(-1.0)),
        (4.9, rest),
        (9.0, rest),
    ];
    play(&keys, u)
}

/// Spins the club over the ball before he will touch it.
pub fn overture(t: f32, p: Pose) -> Pose {
    const LONG: f32 = 1.30;
    let k = (t / LONG).clamp(0.0, 1.0);
    let spin = eased(
        stage().with(|q| {
            q.root.x = -0.05;
            q.chest = v(14.0, 2.0, 0.0);
            baton(q, 0, v(0.24, 1.26 + 0.05 * (k * PI).sin(), 0.46), TAU * 2.0 * k);
            q.hands[1] = empty(v(-0.42, 1.30 + 0.12 * (k * TAU).sin(), 0.22));
            q.look = v(0.25, -0.02, 1.0);
            q.face = face(&[(SMIRK, 0.8), (BROWS, 0.6)]);
        }),
        [-0.014, 0.038, 0.022, 0.347, -0.437, 0.229, -0.155, -0.911, 0.695, 0.040, -0.901, 0.159],
        [0.001, 0.009, 0.028, 0.155, -0.183, 0.095, -0.030, -0.048, 0.049, -0.594, 0.879, -0.519, 0.034],
    );
    // Caught as a cane first, then laid to the ball.
    if t < LONG {
        return spin;
    }
    let lay = eased(
        stage().mix(&p, 0.5),
        [-0.002, -0.034, -0.028, -0.106, 0.267, 0.015, -0.312, -0.041, -0.111, -0.204, 0.149, -0.035],
        [0.0, -0.002, -0.003, -0.032, 0.018, 0.010, -0.011, 0.0, -0.004, 0.016, 0.040, 0.020, 0.001],
    );
    play(
        &[
            (0.0, spin),
            (
                0.22,
                eased(
                    loose(stage()),
                    [0.022, 0.007, 0.010, 0.046, 0.676, -0.516, 0.161, -0.467, -0.126, 0.428, 0.819, 0.689],
                    [0.0; 13],
                ),
            ),
            (0.36, stage()),
            (0.64, lay),
            (0.92, p),
            (9.0, p),
        ],
        t - LONG,
    )
}

/// Where the silk comes from, and how much of it is out, metres.
type Silk = Option<(Vec3, f32)>;

/// The club stands in the air by itself. Naturally there are no wires.
fn hover(p: &mut Pose, t: f32) {
    p.hands[0].lock = 0.0;
    p.grip = v(0.44, 1.17 + 0.015 * (t * 2.2).sin(), 0.55);
    p.shaft = v(0.03, -1.0, 0.02).normalize();
}

/// One silk after another, tied together, out of `from`.
fn silks(t: f32, low: bool) -> (Pose, Silk) {
    let from = if low { v(0.02, 0.03, 0.62) } else { v(0.09, 1.12, 0.40) };
    let base = if low {
        // On one knee beside the hole.
        stage().with(|p| {
            p.hips = v(0.0, -0.45, 0.0);
            p.hip = v(0.0, 6.0, 0.0);
            p.chest = v(0.0, 12.0, 0.0);
            p.feet =
                [Foot { at: v(0.17, 0.0, 0.34), yaw: 12.0, heel: 0.0 }, Foot { at: v(-0.13, 0.02, -0.36), yaw: 0.0, heel: 76.0 }];
            p.grip = v(0.44, 0.86, 0.30);
            p.shaft = v(0.10, -0.98, 0.10);
        })
    } else {
        stage().with(|p| {
            p.hands[0].lock = 0.0;
            p.hands[0] = fist(from, v(-0.6, 0.3, 0.6));
            p.hands[0].palm = v(-0.85, -0.1, -0.4);
            hover(p, t);
        })
    };
    let hand = |at: Vec3| {
        base.with(|p| {
            p.hands[1] = fist(at, v(0.3, 0.8, 0.4));
            p.hands[1].palm = v(0.5, 0.0, -0.85);
            p.look = (at - v(0.0, if low { 1.15 } else { 1.55 }, 0.05)).normalize().lerp(v(0.0, 0.1, 1.0), 0.35);
            p.face = face(&[(SURPRISE, 0.6), (BROWS, 0.9), (SMILE, 0.4)]);
        })
    };
    // Pull, let go, reach down again: three times, each a longer one.
    let near = hand(from + v(-0.06, 0.08, 0.02));
    let near = if low {
        eased(
            near,
            [0.015, -0.011, -0.019, -0.379, 0.730, 0.477, 0.034, -0.244, -0.207, -0.554, -0.309, 0.211],
            [0.001, 0.003, 0.002, 0.060, -0.134, 0.108, -0.026, 0.014, 0.018, 0.046, 0.004, -0.040, 0.062],
        )
    } else {
        eased(
            near,
            [0.0, 0.0, 0.0, 0.006, -0.016, 0.069, -0.577, 0.035, 0.271, -0.115, -0.100, -0.229],
            [-0.009, 0.001, -0.009, 0.034, -0.063, 0.084, 0.0, 0.0, 0.0, -0.114, -0.162, 0.542, 0.0],
        )
    };
    let tops = if low {
        [
            eased(
                hand(v(-0.22, 1.05, 0.52)),
                [-0.001, 0.002, 0.0, 0.0, 0.0, 0.0, -0.088, -0.084, -0.073, 0.052, 0.004, -0.012],
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.032, -0.057, -0.007, 0.0],
            ),
            eased(
                hand(v(-0.34, 1.38, 0.42)),
                [0.0, 0.0, 0.0, -0.003, -0.015, 0.002, 0.0, 0.0, 0.0, 0.040, -0.009, 0.040],
                [0.0; 13],
            ),
            eased(hand(v(-0.42, 1.52, 0.26)), [0.0; 12], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.013]),
        ]
    } else {
        [
            eased(
                hand(v(-0.30, 1.40, 0.42)),
                [0.002, 0.001, 0.002, 0.0, 0.0, 0.0, 0.015, 0.001, -0.008, -0.012, 0.075, -0.009],
                [0.0; 13],
            ),
            eased(
                hand(v(-0.44, 1.64, 0.30)),
                [0.0, -0.003, -0.002, -0.001, 0.008, -0.002, 0.046, -0.007, 0.025, 0.013, -0.027, 0.024],
                [0.0; 13],
            ),
            eased(
                hand(v(-0.46, 1.78, 0.16)),
                [0.010, -0.018, 0.007, 0.050, -0.025, 0.123, 0.042, -0.069, -0.101, -0.160, 0.045, -0.013],
                [0.002, -0.011, 0.007, 0.185, 0.112, 0.131, 0.187, -0.069, 0.075, 0.364, -0.352, 0.218, -0.053],
            ),
        ]
    };
    let reach = stage().mix(&near, 0.5).with(|p| {
        p.hands[1] = fist(v(-0.36, 1.16, 0.44), v(0.3, 0.6, 0.7));
    });
    let mut keys = vec![(0.0, stage()), (0.22, reach), (0.45, near)];
    let mut at = 0.45;
    for (i, top) in tops.iter().enumerate() {
        keys.extend([(at + 0.42, *top), (at + 0.52, *top)]);
        at += 0.52;
        if i < 2 {
            keys.push((at + 0.24, near));
            at += 0.24;
        }
    }
    let high = eased(
        tops[2].with(|p| {
            p.chest.y -= 10.0;
            if !low {
                // On its way back to the club.
                p.hands[0].palm = v(-0.9, 0.0, 0.1);
                p.hands[0].fingers = v(0.1, -0.35, 0.75);
            }
            p.look = v(0.05, 0.12, 1.0);
            p.face = face(&[(LAUGH, 0.8), (BROWS, 0.7), (JAW, 0.3)]);
        }),
        if low {
            [0.004, 0.017, 0.0, -0.07, -0.05, 0.237, -1.096, -0.243, 0.254, 0.26, 0.256, -0.377]
        } else {
            [0.0, 0.0, 0.0, -0.009, 0.003, 0.006, -0.002, -0.001, 0.001, 0.431, 0.071, 0.066]
        },
        [0.0; 13],
    );
    if low {
        // Up again with the club well out of the way of the knee.
        let up = eased(
            high.mix(&stage(), 0.5).with(|p| {
                p.hips.y = -0.20;
                p.grip = v(0.48, 1.00, 0.34);
                p.hands[1] = fist(v(-0.34, 1.22, 0.36), v(0.3, 0.7, 0.5));
            }),
            [0.044, -0.002, 0.005, 0.120, 0.059, 0.006, -0.033, 0.091, 0.035, 0.046, -0.158, -0.001],
            [-0.011, 0.009, -0.008, -0.042, 0.048, -0.081, 0.020, -0.041, 0.058, 0.047, 0.356, 0.286, 0.038],
        );
        keys.extend([(at + 0.35, high), (at + 1.15, high), (at + 1.50, up), (at + 1.85, stage()), (9.0, stage())]);
    } else {
        keys.extend([(at + 0.35, high), (9.0, high)]);
    }
    let p = play(&keys, t);
    // What is out never goes back in.
    let mut out = 0.0f32;
    let steps = [(0.45, 0.45), (1.21, 0.75), (1.97, 0.95)];
    for (from, much) in steps {
        out += much * smooth((t - from) / 0.42);
    }
    (p, (t > 0.45).then_some((from, out)))
}

/// The whole programme: silks out of the fist, thrown high, and two deep bows.
fn finale(t: f32) -> (Pose, Silk) {
    const THROWN: f32 = 2.75;
    if t < THROWN {
        return silks(t, false);
    }
    let u = t - THROWN;
    let wide = |y: f32| {
        stage().with(|p| {
            p.hands[0].lock = 0.0;
            p.hands[0] = open(v(0.66, y, 0.12), v(0.0, 0.5, 0.9), v(0.75, 0.65, 0.1));
            p.hands[1] = open(v(-0.66, y, 0.12), v(0.0, 0.5, 0.9), v(-0.75, 0.65, 0.1));
            hover(p, t);
            p.chest.y = -10.0;
            p.look = v(0.0, 0.22, 1.0);
            p.face = face(&[(LAUGH, 1.0), (BROWS, 0.8), (JAW, 0.4)]);
        })
    };
    let bow = eased(
        wide(0.92).with(|p| {
            p.hips = v(0.0, -0.05, -0.14);
            p.hip.y = 34.0;
            p.chest.y = 66.0;
            p.look = v(0.0, -0.35, 1.0);
            p.feet[0].at.z = 0.24;
            p.face = face(&[(SMILE, 0.8), (0, 1.0), (1, 1.0)]);
        }),
        [0.0, 0.0, 0.0, -0.162, -0.087, -0.191, -0.480, -0.599, -0.158, 0.159, -0.144, 0.377],
        [0.020, 0.007, 0.016, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.228, -0.274, -0.118, 0.0],
    );
    let from = silks(THROWN, false).0;
    let keys =
        [(0.0, from), (0.22, wide(1.72)), (0.60, wide(1.60)), (1.05, bow), (1.45, bow), (1.90, wide(1.45)), (9.0, wide(1.40))];
    (play(&keys, u), None)
}

/// A ball in the glove. Then not. Then behind the ear.
fn palming(t: f32) -> (Pose, bool) {
    let show = |at: Vec3, curl: f32| {
        eased(
            stage().with(|p| {
                p.hands[1] = Hand { at, palm: v(0.10, 0.75, 0.75), fingers: v(0.30, 0.55, 0.70), curl, ..default() };
                p.look = v(at.x * 1.2, -0.12, 1.0);
                p.face = face(&[(SMIRK, 0.6), (BROWS, 0.7)]);
            }),
            [0.003, -0.011, -0.001, 0.038, 0.160, 0.063, 0.219, -0.306, 0.185, 0.008, 0.224, -0.235],
            [-0.002, -0.013, 0.003, -0.020, -0.030, 0.022, 0.012, 0.034, -0.075, 0.0, 0.0, 0.0, -0.010],
        )
    };
    let hold = v(-0.28, 1.30, 0.46);
    let gone = eased(
        show(v(-0.36, 1.40, 0.44), 0.0).with(|p| {
            p.hands[1].palm = v(0.0, 0.2, 1.0);
            p.hands[1].fingers = v(-0.2, 1.0, 0.1);
            p.look = v(0.0, 0.05, 1.0);
            p.face = face(&[(SURPRISE, 0.7), (BROWS, 1.0)]);
        }),
        [0.006, -0.010, 0.009, -0.087, 0.080, -0.045, 0.126, -0.026, 0.105, 0.0, 0.0, 0.0],
        [-0.002, 0.012, 0.006, -0.035, -0.065, -0.002, 0.043, -0.009, 0.007, -0.205, -0.127, -0.352, 0.015],
    );
    let ear = eased(
        stage().with(|p| {
            p.hands[1] = Hand {
                at: v(-0.17, 1.62, 0.06),
                palm: v(0.9, 0.0, 0.2),
                fingers: v(0.1, 0.9, -0.3),
                curl: 0.5,
                elbow: v(-0.9, 0.4, 0.2),
                ..default()
            };
            p.tilt = -9.0;
            p.look = v(-0.15, 0.05, 1.0);
            p.face = face(&[(SMIRK, 0.9), (BROWS, 0.6)]);
        }),
        [0.002, -0.007, 0.003, -0.027, 0.014, -0.017, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.019, 0.0, 0.013, -0.003, -0.002, 0.0, 0.003, -0.009, -0.013, 0.0],
    );
    let there = eased(
        show(v(-0.34, 1.46, 0.46), 0.25).with(|p| p.face = face(&[(SMILE, 1.0), (BROWS, 0.5), (1, 1.0)])),
        [0.002, -0.003, 0.003, -0.255, 0.026, -0.028, -0.227, 0.026, -0.046, 0.185, -0.100, 0.016],
        [0.0; 13],
    );
    let keys = [
        (0.0, stage()),
        (0.35, show(hold, 0.25)),
        (0.80, show(hold, 0.25)),
        (0.95, show(hold, 1.0)),
        (1.15, show(hold, 1.0)),
        (1.35, gone),
        (1.75, gone),
        (2.05, ear),
        (2.25, ear),
        (2.55, there),
        (3.1, there),
        (3.7, stage()),
        (9.0, stage()),
    ];
    let p = play(&keys, t);
    let on = (0.25..1.05).contains(&t) || (2.18..3.3).contains(&t);
    (p, on)
}

/// The wand does not work. He knocks on it, listens to it and looks down the end.
fn faulty(t: f32) -> Pose {
    let base = stage().with(|p| p.face = face(&[(FROWN, 0.6), (BROWS, 0.5)]));
    let hold = eased(
        base.with(|p| {
            p.grip = v(0.26, 1.18, 0.34);
            p.shaft = v(-0.55, 0.80, 0.22).normalize();
            p.club_face = v(0.6, 0.5, 0.0);
            p.look = v(-0.10, 0.02, 1.0);
            p.tilt = -6.0;
        }),
        [-0.011, -0.009, -0.004, -0.002, 0.014, 0.031, 0.022, 0.084, -0.210, -0.184, -0.258, 0.203],
        [0.0; 13],
    );
    let knock = |k: f32| {
        eased(
            hold.with(|p| {
                p.hands[1] = fist(v(-0.02 - 0.13 * k, 1.50, 0.38), v(0.5, 0.7, 0.3));
                p.hands[1].palm = v(0.8, -0.3, 0.0);
                p.shaft = v(-0.55 + 0.05 * (1.0 - k), 0.80, 0.22).normalize();
            }),
            [0.003, 0.002, -0.002, -0.054, 0.021, 0.111, -0.006, 0.045, -0.034, 0.009, -0.050, 0.070],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.082],
        )
    };
    let ear = eased(
        base.with(|p| {
            p.grip = v(0.21, 1.60, 0.24);
            p.shaft = v(0.42, -0.86, 0.28).normalize();
            p.tilt = -15.0;
            p.look = v(0.30, 0.05, 1.0);
            p.face = face(&[(SURPRISE, 0.4), (BROWS, 0.9)]);
            p.hands[1] = open(v(-0.40, 1.22, 0.36), v(0.0, -1.0, 0.0), v(0.1, 0.2, 1.0));
        }),
        [0.011, -0.007, 0.003, 0.002, -0.001, -0.001, -0.105, -0.484, -0.085, 0.242, 0.109, 0.032],
        [0.0; 13],
    );
    let sorry = eased(
        base.with(|p| {
            p.hands[1] = open(v(-0.46, 1.12, 0.30), v(0.1, 1.0, 0.1), v(-0.7, 0.15, 0.6));
            p.tilt = 8.0;
            p.face = face(&[(SAD, 0.7), (SMIRK, 0.4), (BROWS, 0.7)]);
        }),
        [0.005, -0.001, 0.001, 0.0, 0.0, 0.0, 0.028, -0.027, 0.001, 0.133, -0.097, 0.032],
        [-0.004, 0.004, -0.006, 0.012, 0.005, -0.003, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    );
    let keys = [
        (0.0, base),
        (0.40, knock(1.0)),
        (0.52, knock(0.0)),
        (0.68, knock(1.0)),
        (0.80, knock(0.0)),
        (0.96, knock(1.0)),
        (1.08, knock(0.0)),
        (1.50, ear),
        (2.15, ear),
        (2.65, sorry),
        (3.4, sorry),
        (4.0, base),
        (9.0, base),
    ];
    play(&keys, t)
}

/// His bag stands here: metres to the side he faces from the ball, and ahead of it.
const BAG: (f32, f32) = (-2.15, -0.80);

/// One arm over the face, four steps back, and he is gone. More or less.
fn vanish(t: f32) -> Pose {
    let base = stage().with(|p| p.face = face(&[(SURPRISE, 0.6), (SAD, 0.4)]));
    let cloak = eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(0.10, 1.44, 0.40),
                palm: v(0.0, 0.0, -1.0),
                fingers: v(0.95, 0.10, 0.0),
                curl: 0.2,
                elbow: v(-0.7, 0.8, 0.5),
                ..default()
            };
            p.chest = v(20.0, 14.0, 0.0);
            p.look = v(0.05, -0.08, 1.0);
            p.face = face(&[(ANGRY, 0.4), (SMIRK, 0.5)]);
        }),
        [0.030, -0.037, -0.027, -0.344, 0.082, 0.246, 0.302, 0.283, -0.369, 0.459, -0.033, 0.469],
        [0.038, -0.017, 0.038, -0.256, 0.092, 0.180, -0.229, -0.136, -0.488, -0.081, 0.393, -0.322, -0.048],
    );
    // Behind the bag as the camera sees it.
    let spot = v(-0.86, 0.0, -1.42);
    let walk = |k: f32| {
        cloak.with(|p| {
            let a = k * PI * 4.0;
            p.root = spot * k + v(0.0, 0.02 * a.sin().abs(), 0.0);
            p.hips.y = -0.12 - 0.10 * k;
            p.chest.y = 22.0;
            // The arm stays before the face.
            p.hands[1].at += v(0.0, -0.10 - 0.10 * k, 0.07);
            for s in 0..2 {
                let b = a + s as f32 * PI;
                p.feet[s].at = v(if s == 0 { 0.09 } else { -0.09 }, 0.13 * b.sin().max(0.0), 0.06 - 0.16 * b.cos());
                p.feet[s].heel = 30.0 * b.sin().max(0.0);
            }
        })
    };
    let hide = |up: f32| {
        eased(
            base.with(|p| {
                p.root = spot;
                p.hips = v(0.0, -0.56 + 0.26 * up, -0.08);
                p.hip.y = 26.0;
                p.chest = v(0.0, 46.0 - 16.0 * up, 0.0);
                p.feet = [
                    Foot { at: v(0.13, 0.0, 0.16), yaw: 14.0, heel: 30.0 },
                    Foot { at: v(-0.13, 0.0, -0.02), yaw: -14.0, heel: 44.0 },
                ];
                p.hands[1] =
                    Hand { at: v(-0.10, 0.92, 0.32), palm: v(0.0, -1.0, 0.0), fingers: v(0.3, 0.0, 1.0), curl: 0.6, ..default() };
                p.grip = v(0.40, 0.90, 0.26);
                p.shaft = v(0.62, -0.68, 0.38);
                p.look = v(0.12 * up, 0.04 + 0.05 * up, 1.0);
                p.tilt = 14.0 * up;
                p.face = if up > 0.5 { face(&[(SURPRISE, 0.5), (BROWS, 1.0)]) } else { face(&[(0, 1.0), (1, 1.0), (SAD, 0.6)]) };
            }),
            [0.096, -0.087, 0.008, -0.284, 0.466, 0.379, 0.092, 0.166, -0.018, -0.523, -0.426, -0.143],
            [-0.079, -0.044, -0.012, 0.015, 0.009, 0.133, -0.330, -0.135, -0.275, -0.057, 0.308, 0.011, 0.0],
        )
    };
    let mut keys = vec![(0.0, base), (0.40, cloak), (0.60, cloak)];
    keys.extend((1..=8).map(|i| (0.60 + i as f32 * 0.10, walk(i as f32 / 8.0))));
    keys.extend([
        (1.75, hide(0.0)),
        (2.45, hide(0.0)),
        (2.70, hide(1.0)),
        (3.25, hide(1.0)),
        (3.42, hide(0.0)),
        (9.0, hide(0.0)),
    ]);
    play(&keys, t)
}

/// Smooths the moustache, left and right. Naturally it went well.
fn groom(t: f32) -> Pose {
    patter(2.4 + t.min(2.6))
}

// For the callers.

pub fn feel(style: SwingStyle, f: Feeling, t: f32, n: u32) -> Pose {
    match (style, f) {
        (SwingStyle::Whirl, Feeling::Record) => main_event(t),
        (SwingStyle::Whirl, Feeling::Thrilled) => top_rope(t),
        (SwingStyle::Whirl, Feeling::Pleased) => guns(t),
        (SwingStyle::Whirl, Feeling::Calm) => dust(t),
        (SwingStyle::Whirl, Feeling::Cross) => protest(t),
        (SwingStyle::Whirl, Feeling::Furious) => three_count(t),
        (_, Feeling::Record) => finale(t).0,
        (_, Feeling::Thrilled) => silks(t, n.is_multiple_of(2)).0,
        (_, Feeling::Pleased) => palming(t).0,
        (_, Feeling::Calm) => groom(t),
        (_, Feeling::Cross) => faulty(t),
        (_, Feeling::Furious) => vanish(t),
    }
}

pub fn before(style: SwingStyle, g: &Game, first: bool, p: Pose) -> Option<Pose> {
    let u = g.clock;
    if g.club == Club::Putter {
        return None;
    }
    match style {
        SwingStyle::Whirl if first && u < 1.8 => Some(call_out(u)),
        SwingStyle::Flourish if u < 2.24 => Some(overture(u, p)),
        _ => None,
    }
}

/// Seconds they need to arrive on the select screen.
pub const ENTRANCE: f32 = 2.0;

/// Down off the top rope with a full turn, one fist on the turf, and up into a flex.
pub fn drop_in(t: f32) -> Pose {
    const DOWN: f32 = 0.44;
    let k = (t / DOWN).min(1.0);
    let tuck = landed().with(|p| {
        p.hips = v(0.0, -0.06, 0.0);
        p.hip.y = 10.0;
        p.chest = v(0.0, 18.0, 0.0);
        p.feet =
            [Foot { at: v(0.16, 0.26, 0.22), yaw: 0.0, heel: 26.0 }, Foot { at: v(-0.16, 0.34, 0.10), yaw: 0.0, heel: 40.0 }];
        p.hands[1] = fist(v(-0.52, 1.46, 0.10), v(-0.5, 0.8, 0.1));
        p.grip = v(0.56, 1.30, 0.16);
        p.shaft = v(0.90, 0.40, 0.10).normalize();
        p.face = face(&[(LAUGH, 0.8), (JAW, 0.9)]);
    });
    if t < DOWN {
        return play(&[(0.45, tuck), (0.78, diving()), (1.0, landed())], k).with(|p| {
            p.root.y = 0.95 * (1.0 - k * k);
            p.root_yaw = -360.0 * (1.0 - k).powf(1.5);
        });
    }
    let loud = |k: f32| flex(k).with(|p| p.face = face(&[(LAUGH, 1.0), (JAW, 0.8), (ANGRY, 0.2)]));
    play(
        &[
            (DOWN, landed()),
            (0.58, landed()),
            (0.80, rising()),
            (1.02, loud(-0.6)),
            (1.16, loud(1.0)),
            (1.26, loud(0.4)),
            (1.36, loud(1.0)),
            (1.68, round_outside()),
            (ENTRANCE, corner(0.0)),
        ],
        t,
    )
}

/// On her toes, one fist up, waiting for the bell.
fn bounce(t: f32) -> Pose {
    let (a, b) = ((t * 8.0).sin(), (t * 4.0).sin());
    eased(
        corner(0.0).with(|p| {
            p.root.y = 0.055 * a.max(0.0);
            p.hips.y -= 0.050 * (1.0 - a.abs());
            p.hips.x += 0.055 * b;
            p.hip.z += 4.0 * b;
            p.feet[0].heel += 22.0 * (0.4 + 0.6 * b).max(0.0);
            p.feet[1].heel += 22.0 * (0.4 - 0.6 * b).max(0.0);
            p.chest += v(6.0 * b, 6.0, -5.0 * b);
            p.hands[1] = fist(v(-0.25 + 0.04 * b, 1.34 + 0.04 * a, 0.32), v(0.25, 0.85, 0.45));
            p.face = face(&[(SMIRK, 0.7), (SMILE, 0.6), (ANGRY, 0.2)]);
        }),
        [0.005, -0.012, -0.013, -0.083, 0.024, 0.079, -0.040, 0.031, 0.062, -0.037, 0.016, -0.013],
        [0.0; 13],
    )
}

/// Two quick ones and a big one at nobody in particular.
fn jabs(t: f32) -> Pose {
    let guard = eased(
        corner(0.0).with(|p| {
            p.hips.y = -0.07;
            p.chest = v(-14.0, 6.0, 0.0);
            p.hands[1] = fist(v(-0.24, 1.38, 0.30), v(0.2, 0.9, 0.4));
            p.face = face(&[(ANGRY, 0.7), (SMIRK, 0.5)]);
        }),
        [0.004, -0.014, -0.006, -0.027, 0.117, 0.159, -0.987, -0.096, -0.150, 0.808, 0.314, -0.048],
        [-0.003, 0.003, -0.004, 0.055, -0.004, 0.001, 0.005, 0.009, 0.009, -0.017, 0.026, -0.121, 0.002],
    );
    let hit = |far: f32| {
        eased(
            guard.with(|p| {
                p.chest.x = 3.0 + 15.0 * far;
                p.hip.x = 16.0 * far;
                p.feet[1].heel = 26.0 * far;
                p.hands[1] = fist(v(-0.10, 1.42, 0.60 + 0.08 * far), v(0.1, 0.0, 1.0));
                p.hands[1].palm = v(0.3, -1.0, 0.0);
                p.face = face(&[(ANGRY, 0.8), (JAW, 0.3 + 0.3 * far)]);
            }),
            [-0.002, 0.002, 0.002, 0.005, -0.026, -0.046, 0.181, -0.091, 0.154, -0.207, -0.136, 0.039],
            [0.0; 13],
        )
    };
    let big = eased(
        hit(1.0),
        [0.0, -0.001, 0.003, 0.090, 0.215, 0.114, -0.143, -0.147, -0.088, 0.178, 0.285, -0.265],
        [-0.003, -0.001, 0.001, 0.011, -0.015, -0.003, -0.004, 0.004, -0.004, 0.003, 0.0, -0.072, 0.0],
    );
    play(
        &[
            (0.0, corner(0.0)),
            (0.25, guard),
            (0.36, hit(0.2)),
            (0.50, guard),
            (0.61, hit(0.2)),
            (0.78, guard),
            (0.98, big),
            (1.08, big),
            (1.46, guard),
            (1.80, corner(0.0)),
        ],
        t,
    )
}

/// He was not there. Now he is: up out of a crouch with a whirl, and the club goes round like a wand.
pub fn appear(t: f32) -> Pose {
    const UP: f32 = 0.50;
    const SPUN: f32 = 1.30;
    let hidden = eased(
        stage().with(|p| {
            p.hips = v(0.0, -0.40, -0.04);
            p.hip.y = 16.0;
            p.chest = v(10.0, 34.0, 0.0);
            p.feet = [
                Foot { at: v(0.14, 0.0, 0.18), yaw: 20.0, heel: 10.0 },
                Foot { at: v(-0.14, 0.0, -0.06), yaw: -20.0, heel: 30.0 },
            ];
            p.hands[1] = Hand {
                at: v(0.03, 1.16, 0.46),
                palm: v(0.1, 0.2, -1.0),
                fingers: v(0.9, 0.35, 0.0),
                curl: 0.15,
                elbow: v(-0.8, 0.5, 0.2),
                ..default()
            };
            p.grip = v(0.50, 1.00, 0.20);
            p.shaft = v(0.70, -0.50, 0.40).normalize();
            p.face = face(&[(SMIRK, 0.6), (BROWS, 0.8)]);
        }),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.104, -0.112, -0.080],
        [-0.002, -0.005, 0.007, 0.0, 0.0, 0.0, 0.001, -0.007, -0.004, 0.005, -0.004, 0.011, 0.002],
    );
    let k = ((t - UP) / (SPUN - UP)).clamp(0.0, 1.0);
    let there = stage().with(|p| {
        p.chest = v(0.0, -9.0, 0.0);
        p.hips.y = 0.01;
        baton(p, 0, v(0.50, 1.40 - 0.08 * k, 0.30), PI + TAU * 1.5 * k);
        p.hands[1] = empty(v(-0.42, 1.50 + 0.06 * (k * PI).sin(), 0.24));
        p.look = v(0.0, 0.12, 1.0);
        p.face = face(&[(LAUGH, 0.7), (BROWS, 0.9), (JAW, 0.3)]);
    });
    if t < SPUN {
        let up = eased(
            hidden.with(|p| {
                // The club points away from him all the way up.
                p.grip = v(0.54, 1.24, 0.24);
                p.shaft = v(0.92, 0.20, 0.30).normalize();
                p.hips.y = -0.18;
                p.hands[1].at = v(-0.14, 1.12, 0.52);
            }),
            [0.003, -0.009, 0.009, -0.065, 0.030, 0.102, -0.846, -0.386, -0.149, -0.071, -2.094, -0.021],
            [0.017, 0.007, 0.064, -0.007, 0.001, -0.020, 0.046, -0.122, 0.021, -0.162, -0.261, 0.058, -0.014],
        );
        let mut p = play(&[(0.0, hidden), (0.24, up), (UP, there), (SPUN, there)], t);
        if t >= UP {
            p = there;
        }
        p.root_yaw = -360.0 * (1.0 - smooth(t / UP));
        return p;
    }
    let cane = stage().with(|p| {
        p.hands[1] = empty(v(-0.42, 1.36, 0.30));
        p.face = face(&[(SMILE, 0.8), (1, 1.0), (BROWS, 0.6)]);
    });
    play(&[(SPUN, there), (SPUN + 0.20, loose(cane)), (SPUN + 0.32, cane), (ENTRANCE - 0.2, cane), (ENTRANCE, stage())], t)
}

/// On the select screen, once they have arrived: they cannot stand still. With what the magician has out.
fn on_stage(style: SwingStyle, t: f32) -> (Pose, Silk, bool) {
    let plain = |p: Pose| (p, None, false);
    if style == SwingStyle::Whirl {
        return plain(match t.rem_euclid(13.6) {
            u if u < 1.6 => bounce(u),
            u if u < 5.0 => guns(u - 1.6),
            u if u < 6.4 => bounce(u - 5.0),
            u if u < 8.6 => call_out(u - 6.4),
            u if u < 10.0 => bounce(u - 8.6),
            u if u < 11.8 => jabs(u - 10.0),
            u => dust(u - 11.8),
        });
    }
    match t.rem_euclid(12.1) {
        u if u < 2.6 => plain(patter(u + 2.0)),
        u if u < 6.3 => {
            let (p, ball) = palming(u - 2.6);
            (p, None, ball)
        }
        u if u < 6.6 => plain(stage().mix(&overture(0.0, stage()), smooth((u - 6.3) / 0.3))),
        u if u < 8.5 => plain(overture(u - 6.6, stage())),
        u => {
            let (p, silk) = silks(u - 8.5, false);
            // Then the club comes back to his hand.
            let front = eased(
                loose(stage()).with(|p| p.hands[1] = empty(v(-0.42, 1.24, 0.34))),
                [0.004, 0.004, 0.009, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0; 13],
            );
            let p = if u < 11.1 { p } else { play(&[(0.0, p), (0.40, front), (0.85, loose(stage()))], u - 11.1) };
            (p, silk.filter(|_| u < 11.1), false)
        }
    }
}

pub fn show(style: SwingStyle, t: f32) -> Pose {
    on_stage(style, t).0
}

pub fn wait(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Whirl { corner(t) } else { patter(t) }
}

/// How long to stay with them after a shot, seconds.
pub fn stay(f: Feeling) -> f32 {
    match f {
        Feeling::Thrilled | Feeling::Furious => 4.6,
        Feeling::Pleased | Feeling::Cross => 3.8,
        _ => 0.0,
    }
}

pub fn portrait(style: SwingStyle) -> [f32; 11] {
    if style == SwingStyle::Whirl { face(&[(SMILE, 1.0), (SMIRK, 0.4)]) } else { face(&[(SMIRK, 0.8), (BROWS, 0.7)]) }
}

/// Who comes along to watch, and what stands about.
pub fn layout(style: SwingStyle) -> Vec<(Thing, f32, f32)> {
    let mut all = vec![];
    if style == SwingStyle::Whirl {
        // Her own ringside.
        for (i, id) in ["fan_08", "fan_05", "fan_11", "fan_07", "fan_01"].into_iter().enumerate() {
            all.push((Thing::Fan(id, Manner::Rowdy), -6.4 - (i % 2) as f32 * 1.0, -0.2 - i as f32 * 1.3));
        }
        all.push((Thing::Fan("fan_04", Manner::Shocked), 6.6, -3.4));
        return all;
    }
    // The few who remember him.
    for (i, id) in ["fan_04", "fan_10", "fan_12"].into_iter().enumerate() {
        all.push((Thing::Fan(id, Manner::Polite), -6.5 - (i % 2) as f32 * 0.8, -0.6 - i as f32 * 1.1));
    }
    all.push((Thing::Bag, BAG.0, BAG.1));
    all
}

// The things he pulls out of thin air.

#[derive(Component)]
pub struct Trick {
    owner: Entity,
    /// Silks in a row, then the ball.
    part: usize,
}

const SILKS: usize = 11;
/// Part number of her ring corner.
const CORNER: usize = SILKS + 1;
/// Length of one silk between its knots.
const LONG: f32 = 0.22;

/// A square of silk pinched at both ends, with a ripple through it.
fn silk_mesh() -> Mesh {
    let (n, m) = (9, 7);
    let mut at = vec![];
    let mut out = vec![];
    for i in 0..n {
        let y = i as f32 / (n - 1) as f32;
        let wide = 0.012 + 0.066 * (y * PI).sin().max(0.0).powf(0.7);
        for j in 0..m {
            let x = j as f32 / (m - 1) as f32 * 2.0 - 1.0;
            let fold = (x * 5.0 + y * 3.0).sin() * 0.020 * (y * PI).sin();
            at.push([x * wide, -y * LONG, fold]);
            out.push(Vec3::new(-(x * 5.0 + y * 3.0).cos() * 0.9, 0.1, 1.0).normalize().to_array());
        }
    }
    let mut f = vec![];
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            let a = (i * m + j) as u32;
            f.extend([a, a + m as u32, a + 1, a + 1, a + m as u32, a + m as u32 + 1]);
        }
    }
    let uv = vec![[0.0f32, 0.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(f))
}

/// A corner of the ring: padded post, two short posts and three ropes each way. The origin is where she stands.
fn ring_corner(commands: &mut Commands, e: Entity, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let mut paint = |c: u32, rough: f32, metallic: f32| {
        mats.add(StandardMaterial { base_color: hue(c), perceptual_roughness: rough, metallic, ..default() })
    };
    let (violet, gold) = (paint(0x5B2AA8, 0.5, 0.0), paint(0xF6B52C, 0.35, 0.3));
    let ropes = [paint(0x18A8A0, 0.6, 0.0), paint(0xF4EFE2, 0.6, 0.0), paint(0xE8388A, 0.6, 0.0)];
    let front = v(0.0, 0.0, 0.46);
    let mut parts = vec![];
    let mut rod = |a: Vec3, b: Vec3, r: f32, m: &Handle<StandardMaterial>| {
        let t = Transform::from_translation((a + b) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)));
        parts.push((meshes.add(Capsule3d::new(r, a.distance(b))), m.clone(), t));
    };
    rod(front - Vec3::Y * 0.1, front + Vec3::Y * (ROPE + 0.10), 0.040, &violet);
    rod(front + Vec3::Y * (ROPE + 0.15), front + Vec3::Y * (ROPE + 0.16), 0.052, &gold);
    for x in [-1.0, 1.0] {
        let side = v(0.98 * x, 0.0, -0.34);
        rod(side - Vec3::Y * 0.1, side + Vec3::Y * (ROPE + 0.05), 0.030, &violet);
        rod(side + Vec3::Y * (ROPE + 0.09), side + Vec3::Y * (ROPE + 0.10), 0.040, &gold);
        for (i, m) in ropes.iter().enumerate() {
            let y = Vec3::Y * (ROPE * (i + 1) as f32 / 3.0 - 0.016);
            rod(front + y, side + y, 0.015, m);
            let pad = front + y + (side - front).normalize() * 0.07;
            rod(pad - Vec3::Y * 0.03, pad + Vec3::Y * 0.03, 0.034, &gold);
        }
    }
    commands.spawn((Trick { owner: e, part: CORNER }, Transform::default(), Visibility::Hidden, ChildOf(e))).with_children(|c| {
        for (mesh, m, t) in parts {
            c.spawn((Mesh3d(mesh), MeshMaterial3d(m), t));
        }
    });
}

/// Knots along the silk: tight from where it comes to the hand, then hanging down from there.
fn along(from: Vec3, hand: Vec3, out: f32, t: f32) -> Vec<Vec3> {
    let tight = from.distance(hand);
    let mut knots = vec![];
    for i in 0..=SILKS {
        let s = out - i as f32 * LONG;
        // The first silk is the loose end.
        let from_hand = out - tight - i as f32 * LONG;
        if from_hand < 0.0 {
            if s < 0.0 {
                break;
            }
            knots.push(from.lerp(hand, (s / tight.max(0.01)).min(1.0)));
        } else {
            let wave = (t * 3.1 + from_hand * 6.0).sin() * 0.05 * from_hand.min(1.0);
            let low = (hand.y - from_hand).max(0.03);
            let lies = (from_hand - hand.y + 0.03).max(0.0);
            knots.push(v(hand.x - 0.05 - 0.10 * from_hand - lies * 0.7 + wave, low, hand.z + 0.05 + wave * 0.6 + lies * 0.4));
        }
    }
    knots
}

/// Her ring corner, the silk and the ball in his glove, and a little paper in the air.
pub fn tricks(
    mut commands: Commands,
    (game, round, time): (Option<Res<Game>>, Option<Res<Round>>, Res<Time>),
    profile: Res<Profile>,
    actors: Query<(Entity, &Actor, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut bits: ResMut<Bits>,
    mut sounds: MessageWriter<Play>,
    mut shown: Query<(Entity, &Trick, &mut Transform, &mut Visibility), Without<Actor>>,
    mut last: Local<f32>,
) {
    let calm = profile.settings.calm;
    for (e, a, spot) in &actors {
        if let (SwingStyle::Whirl, Who::Golfer(i), Some(g), Some(round)) = (a.style, a.who, &game, &round)
            && i == round.turn
            && let Motion::Feel(f, s) = g.motion
        {
            let s = act::felt(g, round, s);
            let up = if matches!(g.stage, Stage::Replay) { 0.0 } else { risen(f, s) };
            let mut there = false;
            for (_, _, mut t, mut vis) in shown.iter_mut().filter(|(_, t, ..)| t.owner == e) {
                there = true;
                let k = a.skel.as_ref().map_or(1.0, |s| s.size);
                // It stays where it came up while she turns in the air.
                if let Some(pose) = a.pose.as_ref().filter(|_| s < LEAP) {
                    t.rotation = Quat::from_rotation_y(pose.root_yaw.to_radians());
                }
                t.scale = vec3(k, k * up.max(0.001), k);
                vis.set_if_neq(if up > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            }
            if !there && up > 0.0 {
                ring_corner(&mut commands, e, &mut meshes, &mut mats);
            }
            if thuds(f).iter().any(|t| (*last..s).contains(t)) {
                sounds.write(Play("bounce_turf"));
            }
            *last = s;
        }
        let here = a.since.unwrap_or(0.0);
        if a.who == Who::Model && !calm && spot.translation().y < super::BOOTH {
            let now = |t: f32| (here - time.delta_secs()..here).contains(&t);
            match a.style {
                SwingStyle::Whirl if now(0.48) => _ = sounds.write(Play("bounce_turf")),
                SwingStyle::Flourish if now(0.10) => {
                    bits.confetti(36, spot.translation() + Vec3::Y * 1.0, Vec3::Y * 3.6);
                }
                _ => {}
            }
        }
        if a.style != SwingStyle::Flourish || matches!(a.who, Who::Caddie | Who::Fan { .. }) {
            continue;
        }
        let Some(pose) = &a.pose else { continue };
        let (mut silk, mut ball): (Silk, _) = (None, false);
        if let (Who::Golfer(i), Some(g), Some(round)) = (a.who, &game, &round) {
            if i == round.turn
                && let Motion::Feel(f, s) = g.motion
                && !matches!(g.stage, Stage::Replay)
            {
                let (n, s) = (g.way, act::felt(g, round, s));
                match f {
                    Feeling::Record => {
                        silk = finale(s).1;
                        // Everything in the air at once.
                        if *last < 2.75 && s >= 2.75 {
                            bits.confetti(60, spot.translation() + Vec3::Y * 1.7, Vec3::Y * 4.5);
                        }
                    }
                    Feeling::Thrilled => silk = silks(s, n.is_multiple_of(2)).1,
                    Feeling::Pleased => ball = palming(s).1,
                    _ => {}
                }
                *last = s;
            }
        } else if a.who == Who::Model && (calm || here >= ENTRANCE) {
            (_, silk, ball) = on_stage(a.style, if calm { here } else { here - ENTRANCE });
        }
        let s = usize::from(!(profile.settings.left_handed && a.who != Who::Model));
        let k = a.skel.as_ref().map_or(1.0, |s| s.size);
        let turn = Quat::from_rotation_y(pose.root_yaw.to_radians());
        let place = |p: Vec3| (pose.root + turn * p) * k;
        let mine = shown.iter().any(|(_, t, ..)| t.owner == e);
        if !mine {
            if silk.is_none() && !ball {
                continue;
            }
            let mesh = meshes.add(silk_mesh());
            for part in 0..SILKS {
                let c = [0xD9243B, 0xF6B52C, 0x1FA08C, 0x3E63D8, 0xF4EFE2, 0x8A3FB0][part % 6];
                let m = StandardMaterial {
                    base_color: hue(c),
                    perceptual_roughness: 0.45,
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                };
                commands.spawn((
                    Trick { owner: e, part },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mats.add(m)),
                    Transform::default(),
                    Visibility::Hidden,
                    ChildOf(e),
                ));
            }
            let white = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.4, ..default() };
            commands.spawn((
                Trick { owner: e, part: SILKS },
                Mesh3d(meshes.add(Sphere::new(0.0214))),
                MeshMaterial3d(mats.add(white)),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(e),
            ));
            continue;
        }
        // The hand as it is, not as it was asked to be.
        let knots = silk.map_or(vec![], |(from, out)| {
            let from = if s == 0 { from * v(-1.0, 1.0, 1.0) } else { from };
            along(from, pose.hands[s].at, out, time.elapsed_secs())
        });
        for (_, trick, mut t, mut vis) in shown.iter_mut().filter(|(_, t, ..)| t.owner == e) {
            let on = if trick.part == SILKS {
                if ball {
                    let h = &pose.hands[s];
                    t.translation = place(h.at + h.palm.normalize_or(Vec3::Y) * 0.035 + h.fingers.normalize_or(Vec3::Y) * 0.02);
                }
                ball
            } else if let Some([a, b]) = knots.windows(2).nth(trick.part).map(|w| [place(w[0]), place(w[1])]) {
                let d = b - a;
                let twist = Quat::from_rotation_y(trick.part as f32 * 0.8);
                t.translation = a;
                t.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, d.normalize_or(Vec3::NEG_Y)) * twist;
                t.scale = Vec3::new(1.0, d.length() / LONG, 1.0);
                true
            } else {
                false
            };
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want {
                *vis = want;
            }
        }
    }
}
