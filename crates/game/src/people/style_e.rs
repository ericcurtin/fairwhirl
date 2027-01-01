// SPDX-License-Identifier: Apache-2.0
//! The two champions: one walks in as if the hole were already his, the other can hardly keep his feet on the grass.

use super::{
    moves::*,
    rig::{Foot, Hand, Pose, play},
    show::Entrance,
    style_b::eased,
    style_c,
};
use crate::{
    people::act::{Manner, Thing},
    play::{Feeling, Game, Motion},
};
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;
use std::f32::consts::{PI, TAU};

const PROWL: bool = true;
const SPRING: bool = false;

fn open(at: Vec3, palm: Vec3, fingers: Vec3) -> Hand {
    Hand { at, palm, fingers, curl: 0.12, ..default() }
}

fn bump(x: f32) -> f32 {
    (x.clamp(0.0, 1.0) * PI).sin()
}

/// Pose for a moment of the swing and how fast to reach it.
pub fn swing(st: &Stance, m: Motion, t: f32) -> Option<(Pose, f32)> {
    let prowl = match st.style {
        SwingStyle::Prowl => PROWL,
        SwingStyle::Spring => SPRING,
        _ => return None,
    };
    let putt = st.club == Club::Putter;
    Some(match m {
        Motion::Wait | Motion::Feel(..) => (wait(st.style, t), 8.0),
        Motion::Address => (at_ball(st, prowl, t), if prowl { 7.0 } else { 9.0 }),
        Motion::Back(pull) if putt => (st.back(pull), 20.0),
        Motion::Flick(k, p) if putt => (st.down(k * 0.8, p), 55.0),
        Motion::Down(left, p) if putt => (st.down(0.8 + 0.2 * (1.0 - left / 0.14).clamp(0.0, 1.0), p), 70.0),
        Motion::Through(s, p) if putt => (st.through(s, p), 60.0),
        Motion::Back(pull) => (top(st, prowl, pull), 20.0),
        Motion::Flick(k, p) => (strike(st, prowl, k * 0.8, p), 55.0),
        Motion::Down(left, p) => (strike(st, prowl, 0.8 + 0.2 * (1.0 - left / 0.09).clamp(0.0, 1.0), p), 70.0),
        Motion::Through(s, p) => (after(st, prowl, s, p), if s < 1.4 { 95.0 } else { 14.0 }),
    })
}

fn at_ball(st: &Stance, prowl: bool, t: f32) -> Pose {
    let putt = st.club == Club::Putter;
    st.address().with(|p| {
        if prowl {
            // Only the weight moves, slowly, as if there were all day.
            p.hips.x += 0.008 * (t * 1.3).sin();
            p.face = face(&[(ANGRY, 0.22), (SMIRK, 0.15)]);
        } else {
            let b = if putt { 0.3 } else { 1.0 };
            p.hips.y += 0.007 * b * (t * 5.0).sin().abs();
            p.hips.x += 0.012 * b * (t * 2.5).sin();
            p.face = face(&[(SMILE, 0.45), (BROWS, 0.25)]);
        }
    })
}

/// He stops short and sinks into the grass; the younger one turns until nothing more will turn.
fn top(st: &Stance, prowl: bool, pull: f32) -> Pose {
    if prowl {
        let k = smooth((pull - 0.3) / 0.7);
        return st.back(pull * 0.93).with(|p| {
            p.hips.y -= 0.030 * k;
            p.face = face(&[(ANGRY, 0.30 + 0.35 * k)]);
        });
    }
    let k = smooth((pull - 0.4) / 0.6);
    st.back(pull).with(|p| {
        p.hip.x -= 8.0 * k;
        p.chest.x -= 5.0 * k;
        p.feet[0].heel += 20.0 * k;
        p.grip += v(0.0, 0.05, 0.02) * k;
        p.face = face(&[(SMILE, 0.3 * (1.0 - k)), (BROWS, 0.3), (ANGRY, 0.25 * k)]);
    })
}

fn strike(st: &Stance, prowl: bool, k: f32, power: f32) -> Pose {
    let hard = smooth((power - 0.3) / 0.7);
    if prowl {
        let was = smooth((power - 0.3) / 0.7) * (1.0 - smooth(k / 0.5));
        return st.down(k, power * 0.93).with(|p| {
            p.hips.y -= 0.030 * was.max(bump(k / 0.9) * hard);
            p.face = face(&[(ANGRY, 0.9), (JAW, 0.3)]);
        });
    }
    let was = smooth((power - 0.4) / 0.6) * (1.0 - smooth(k / 0.5));
    st.down(k, power).with(|p| {
        // The hips are off before the hands know about it.
        p.hip.x += 9.0 * bump(k) * hard - 8.0 * was;
        p.chest.x -= 5.0 * was;
        p.feet[0].heel += 20.0 * was;
        p.grip += v(0.0, 0.05, 0.02) * was;
        p.face = face(&[(ANGRY, 0.5), (JAW, 0.4), (BROWS, 0.3)]);
    })
}

/// The hunter spins the club down without a look at it. The other stands on his toes to see how high it goes.
fn after(st: &Stance, prowl: bool, t: f32, power: f32) -> Pose {
    const HELD: f32 = 1.15;
    const SPUN: f32 = 1.15;
    let held = |t: f32| {
        st.through(t, power).with(|p| {
            let k = smooth((t - 0.15) / 0.35);
            if prowl {
                p.face = face(&[(ANGRY, 0.35), (SMIRK, 0.3)]);
            } else {
                p.hips.y += 0.015 * k;
                p.feet[1].heel += 6.0 * k;
                p.look.y += 0.22 * k;
                p.face = face(&[(SMILE, 0.3 + 0.6 * k), (BROWS, 0.6 * k), (JAW, 0.15 * k)]);
            }
        })
    };
    if !prowl || power < 0.35 || t < HELD {
        return held(t);
    }
    let done = held(HELD);
    let turned = eased(
        prowl_wait(0.0).with(|p| {
            p.root_yaw = 58.0;
            p.feet[1].heel = 24.0;
            p.look = v(0.30, 0.10, 0.95);
            p.face = face(&[(SMIRK, 0.6), (ANGRY, 0.25)]);
        }),
        [0.006, 0.004, -0.013, -0.051, 0.051, 0.009, 0.106, 0.365, -0.011, -0.672, -0.736, -0.723],
        [-0.001, 0.014, 0.016, 0.030, -0.046, 0.031, -0.012, -0.045, 0.025, -0.043, 0.333, 0.270, -0.005],
    );
    let u = t - HELD;
    let k = (u / SPUN).clamp(0.0, 1.0);
    let spin = twirl(turned, TAU * 2.0 * (1.0 - (1.0 - k).powf(1.5)));
    if u < SPUN {
        // Down in front of him, at arm's length.
        let over = eased(
            done.mix(&turned, 0.45).with(|p| {
                p.hands[1] = open(v(-0.42, 1.36, 0.28), v(0.4, -0.6, 0.6), v(-0.2, 0.5, 0.8));
                p.grip = v(0.42, 1.50, 0.38);
                p.shaft = v(0.35, 0.90, -0.10).normalize();
            }),
            [-0.013, -0.067, -0.008, -0.198, 0.015, 0.063, -0.143, -0.143, -0.221, -0.103, -0.562, -0.396],
            [0.085, -0.113, -0.068, 0.063, 0.078, -0.100, 0.093, 0.232, 0.045, -0.187, 0.829, -0.240, 0.019],
        );
        let spun = over.mix(&spin, smooth((u - 0.34) / 0.26));
        return done.mix(&spun, smooth(u / 0.36));
    }
    play(&[(0.0, twirl(turned, TAU * 2.0)), (0.35, turned), (9.0, turned)], u - SPUN)
}

/// The club goes round in the hand, an arm's length away from him.
fn twirl(base: Pose, a: f32) -> Pose {
    base.with(|p| {
        p.grip = v(0.60, 1.18, 0.18);
        p.shaft = v(0.22, -a.cos(), a.sin()).normalize();
        p.club_face = v(0.0, a.sin(), a.cos());
        p.baton = 1.0;
    })
}

// The hunter.

/// Still, and looking at something far away.
fn prowl_wait(t: f32) -> Pose {
    let slow = (t * 0.45).sin();
    eased(
        hold_club().with(|p| {
            p.feet =
                [Foot { at: v(0.18, 0.0, 0.10), yaw: 20.0, heel: 0.0 }, Foot { at: v(-0.17, 0.0, 0.03), yaw: -18.0, heel: 0.0 }];
            p.hips = v(-0.012 + 0.010 * slow, -0.020, 0.0);
            p.hip.z = -1.5 + slow;
            p.chest = v(4.0 * slow, -3.0 + (t * 1.2).sin(), 0.0);
            p.grip = v(0.36, 0.98, 0.14);
            p.shaft = v(0.36, -0.82, 0.44).normalize();
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.095, 0.0, -0.02);
            p.hands[1].curl = 0.85;
            p.look = v(0.40 * (t * 0.33).sin(), 0.02, 1.0);
            p.face = face(&[(SMIRK, 0.45), (ANGRY, 0.15)]);
        }),
        [0.0, 0.0, 0.0, -0.262, 0.071, 0.172, 0.0, 0.0, 0.0, 0.001, 0.001, -0.001],
        [0.018, -0.014, 0.015, -0.033, 0.002, -0.005, 0.0, 0.0, 0.0, -0.024, 0.047, -0.015, 0.041],
    )
}

fn off_hip(p: &mut Pose) {
    p.hands[1] = fist(v(-0.42, 1.06, 0.24), v(0.1, 0.5, 0.8));
}

/// The club leaves the grass on the outside before it goes up.
fn outside(prowl: bool) -> Pose {
    let base = if prowl { prowl_wait(0.0) } else { spring_wait(0.0) };
    let (club, free) = if prowl {
        ([-0.030, 0.018, 0.003, -0.158, 0.049, 0.046, 0.050, 0.011, -0.033, -0.477, 0.198, 0.005], [0.0; 13])
    } else {
        (
            [-0.132, 0.003, 0.044, 0.041, 0.435, -0.004, -0.539, -0.815, -0.375, 0.542, 0.404, -0.811],
            [-0.011, 0.004, 0.030, -0.018, -0.050, -0.003, 0.171, -0.047, 0.128, 0.088, -0.022, -0.199, 0.016],
        )
    };
    eased(
        base.with(|p| {
            p.hands[1] = fist(v(-0.42, 1.30, 0.28), v(0.0, 0.9, 0.3));
            p.grip = v(0.52, 1.20, 0.26);
            p.shaft = v(0.90, 0.05, 0.42).normalize();
        }),
        club,
        free,
    )
}

/// A fist from below the belt to above the cap.
fn uppercut(t: f32) -> Pose {
    let base = prowl_wait(0.0);
    let load = eased(
        base.with(|p| {
            off_hip(p);
            p.hips = v(-0.03, -0.12, 0.0);
            p.hip.x = -12.0;
            p.chest = v(-20.0, 14.0, -5.0);
            p.face = face(&[(ANGRY, 0.8), (JAW, 0.2)]);
        }),
        [-0.027, 0.020, -0.003, -0.108, 0.065, -0.044, 0.103, 0.176, -0.078, 0.213, 0.103, -0.153],
        [0.0; 13],
    );
    let swing = eased(
        base.with(|p| {
            p.hips.y = -0.06;
            p.chest = v(4.0, 4.0, 0.0);
            p.hands[1] = fist(v(-0.24, 1.38, 0.40), v(0.0, 1.0, 0.1));
            p.face = face(&[(ANGRY, 0.9), (JAW, 0.6)]);
        }),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.029, 0.179, 0.045, 0.0, 0.0, 0.0],
        [0.027, 0.004, -0.021, 0.036, -0.030, -0.278, 0.009, -0.149, -0.188, 0.053, -0.239, -0.032, 0.085],
    );
    let high = eased(
        base.with(|p| {
            p.hips = v(0.03, 0.0, 0.0);
            p.hip.x = 12.0;
            p.chest = v(16.0, -10.0, 4.0);
            p.feet[1].heel = 26.0;
            p.hands[1] = fist(v(-0.34, 1.78, 0.12), v(-0.05, 1.0, 0.0));
            p.look = v(0.0, 0.16, 1.0);
            p.face = face(&[(ANGRY, 0.7), (JAW, 1.0), (SMILE, 0.3)]);
        }),
        [0.047, -0.020, -0.062, -0.537, 0.053, -0.176, -0.357, -0.039, 0.477, 0.385, -0.290, -0.108],
        [0.0; 13],
    );
    let pull = eased(
        base.with(|p| {
            p.hips.y = -0.05;
            p.chest = v(-6.0, 6.0, 0.0);
            p.hands[1] = fist(v(-0.36, 1.24, 0.30), v(0.0, 0.9, 0.4));
            p.face = face(&[(ANGRY, 0.5), (SMILE, 0.7), (JAW, 0.3)]);
        }),
        [-0.005, -0.059, -0.061, 0.152, 0.086, -0.256, 0.993, 1.312, 0.801, 0.282, -0.623, -0.163],
        [-0.015, -0.001, -0.011, 0.169, -0.144, -0.314, -0.140, 0.161, -0.032, 0.347, 0.210, -0.195, -0.082],
    );
    let keys = [
        (0.0, base),
        (0.34, load),
        (0.48, load),
        (0.62, swing),
        (0.78, high),
        (1.30, high),
        (1.55, pull),
        (1.95, pull),
        (2.6, base),
        (9.0, base),
    ];
    play(&keys, t)
}

/// First nothing at all. Then everything he has kept to himself for eighteen holes.
fn roars(t: f32) -> Pose {
    const STILL: f32 = 0.9;
    let base = prowl_wait(0.0);
    let arms = |sway: f32, jaw: f32| {
        eased(
            base.with(|p| {
                p.hips = v(0.03 * sway, -0.03, 0.0);
                p.hip.z = 3.0 * sway;
                p.chest = v(10.0 * sway, -12.0, 4.0 * sway);
                p.hands[1] = fist(v(-0.40, 1.80, 0.06), v(-0.15, 1.0, 0.0));
                p.grip = v(0.38, 1.66, 0.06);
                p.shaft = v(0.74, 0.67, 0.06).normalize();
                p.club_face = v(-0.10, 0.0, 1.0);
                p.look = v(0.25 * sway, 0.20, 1.0);
                p.face = face(&[(LAUGH, 0.5), (ANGRY, 0.5), (JAW, jaw)]);
            }),
            [0.005, 0.003, 0.001, -0.942, -0.178, 0.183, 0.269, 0.625, -0.602, 0.007, -0.020, -0.017],
            [-0.001, -0.001, 0.001, 0.006, -0.001, -0.029, 0.007, -0.004, 0.004, 0.006, -0.003, -0.012, -0.015],
        )
    };
    let still = base.with(|p| {
        p.look = v(0.0, 0.0, 1.0);
        p.face = face(&[(ANGRY, 0.2)]);
    });
    let breath = still.with(|p| {
        p.chest.y = -8.0;
        p.face = face(&[(0, 1.0), (1, 1.0)]);
    });
    if t < STILL {
        return play(&[(0.0, base), (0.25, still), (0.55, breath), (STILL, still)], t);
    }
    let keys = [
        (0.0, still),
        (0.20, outside(PROWL)),
        (0.45, arms(0.0, 0.9)),
        (0.95, arms(1.0, 1.0)),
        (1.50, arms(-1.0, 1.0)),
        (2.05, arms(0.6, 0.8)),
        (2.50, arms(0.0, 0.4)),
        (2.85, outside(PROWL)),
        (3.30, base),
        (9.0, base),
    ];
    play(&keys, t - STILL)
}

/// One short pull of the fist. More would be showing off.
fn quiet_fist(t: f32) -> Pose {
    let base = prowl_wait(0.0);
    let up = eased(
        base.with(|p| {
            p.hands[1] = fist(v(-0.34, 1.34, 0.32), v(0.0, 1.0, 0.1));
            p.look = v(0.15, 0.02, 1.0);
            p.face = face(&[(ANGRY, 0.3), (SMIRK, 0.5)]);
        }),
        [-0.027, -0.018, 0.073, 0.513, 0.679, 0.310, 0.173, -0.657, 0.965, -0.298, 0.750, 0.562],
        [0.0; 13],
    );
    let pull = eased(
        up.with(|p| {
            p.hands[1] = fist(v(-0.38, 1.16, 0.28), v(0.0, 0.8, 0.5));
            p.hips.y = -0.045;
            p.chest = v(-6.0, 6.0, 0.0);
            p.face = face(&[(SMIRK, 0.8), (SMILE, 0.5), (JAW, 0.15)]);
        }),
        [0.0, 0.0, 0.0, 0.203, -0.126, -0.182, -0.317, 0.132, -0.329, 0.182, 0.182, 0.069],
        [0.0, 0.0, 0.0, -0.220, 0.232, -0.038, 0.082, 0.052, -0.254, 0.224, -0.045, 0.077, -0.015],
    );
    play(&[(0.0, base), (0.32, up), (0.50, pull), (0.95, pull), (1.6, base), (9.0, base)], t)
}

/// He nods, once.
fn one_nod(t: f32) -> Pose {
    let base = prowl_wait(0.0);
    let down = eased(
        base.with(|p| {
            p.look = v(0.0, -0.32, 1.0);
            p.face = face(&[(SMIRK, 0.3)]);
        }),
        [0.001, -0.003, -0.002, 0.359, 0.109, -0.114, 0.0, -0.001, -0.001, 0.115, 0.037, -0.002],
        [0.0; 13],
    );
    play(&[(0.0, base), (0.4, base), (0.75, down), (1.2, base), (9.0, base)], t)
}

/// He looks at the place where the ball went wrong for longer than the place can bear.
fn stare(t: f32, cold: bool) -> Pose {
    let base = prowl_wait(0.0);
    let ice = eased(
        base.with(|p| {
            p.hips.y = -0.03;
            p.chest = v(0.0, 2.0, 0.0);
            p.look = v(0.0, -0.06, 1.0);
            p.face = face(&[(ANGRY, if cold { 0.85 } else { 0.5 }), (FROWN, 0.45)]);
        }),
        [-0.004, -0.001, 0.006, 0.472, 0.159, 0.124, -0.014, -0.034, -0.019, 0.001, 0.001, 0.0],
        [0.0; 13],
    );
    let aside = eased(
        ice.with(|p| {
            p.chest.x = 12.0;
            p.look = v(0.70, -0.04, 0.8);
        }),
        [-0.001, 0.001, -0.001, 0.007, 0.002, 0.0, 0.004, -0.004, -0.008, -0.003, 0.002, -0.004],
        [-0.009, 0.015, 0.002, 0.0, 0.0, 0.0, -0.001, 0.001, 0.0, 0.0, 0.008, -0.004, 0.036],
    );
    let shut = eased(
        ice.with(|p| {
            p.chest = v(0.0, 9.0, 0.0);
            p.look = v(0.0, -0.34, 1.0);
            p.face = face(&[(FROWN, 0.6), (0, 1.0), (1, 1.0)]);
        }),
        [-0.005, 0.003, 0.002, 0.076, -0.034, 0.077, 0.041, 0.039, 0.018, 0.029, -0.019, -0.023],
        [0.0, 0.002, 0.0, 0.001, 0.0, 0.001, 0.0, 0.005, -0.008, -0.015, -0.010, 0.001, -0.031],
    );
    if cold {
        play(
            &[
                (0.0, base),
                (0.5, ice),
                (1.7, ice),
                (2.3, aside),
                (2.9, aside),
                (3.4, shut),
                (4.1, shut),
                (4.6, base),
                (9.0, base),
            ],
            t,
        )
    } else {
        play(&[(0.0, base), (0.4, ice), (1.4, ice), (1.9, shut), (2.5, shut), (3.1, base), (9.0, base)], t)
    }
}

/// The club points at the spot, and the spot knows it.
fn marks(t: f32) -> Pose {
    let base = prowl_wait(0.0);
    let there = eased(
        base.with(|p| {
            p.chest = v(34.0, -2.0, 0.0);
            p.hip.x = 14.0;
            p.grip = v(0.46, 1.22, 0.34);
            p.shaft = v(0.90, 0.16, 0.44).normalize();
            p.look = v(1.0, 0.04, 0.25);
            p.face = face(&[(ANGRY, 0.35), (SMIRK, 0.4)]);
        }),
        [0.145, -0.060, -0.001, -0.076, -0.379, 0.119, -1.041, -0.765, -0.199, 0.223, 0.497, -0.043],
        [-0.030, -0.117, -0.021, 0.175, 0.466, 0.134, -0.186, 0.470, -0.008, -0.479, 1.177, 0.046, -0.068],
    );
    play(&[(0.0, base), (0.45, there), (1.30, there), (1.80, base)], t)
}

/// Out of the dark at the back, without any hurry.
pub fn stalk(t: f32) -> Pose {
    const STOP: f32 = 1.35;
    let base = prowl_wait(0.0);
    let walk = |t: f32| {
        let a = t * 7.0;
        let to_go = 1.0 - t / STOP;
        eased(base, [0.003, -0.004, -0.002, -0.040, 0.031, 0.038, -0.005, 0.004, -0.007, 0.009, -0.005, 0.017], [0.0; 13]).with(
            |p| {
                p.root = v(-0.45 * to_go, 0.015 * (a * 2.0).sin().abs(), -1.05 * to_go);
                p.root_yaw = 20.0;
                p.hips = v(0.018 * a.sin(), -0.07, 0.0);
                p.hip = v(0.0, 7.0, 3.0 * a.sin());
                p.chest = v(7.0 * a.sin(), 9.0, 0.0);
                for s in 0..2 {
                    let a = a + s as f32 * PI;
                    p.feet[s] = Foot {
                        at: v(if s == 0 { 0.10 } else { -0.10 }, a.sin().max(0.0) * 0.10, 0.02 + a.cos() * 0.20),
                        yaw: if s == 0 { 6.0 } else { -6.0 },
                        heel: a.sin().max(0.0) * 30.0,
                    };
                }
                p.hands[1] = fist(v(-0.30, 0.98, 0.14 + 0.10 * a.cos()), v(0.2, 0.2, 1.0));
                p.look = v(-0.20, -0.02, 1.0);
                p.face = face(&[(ANGRY, 0.45), (SMIRK, 0.3)]);
            },
        )
    };
    if t < STOP - 0.1 {
        return walk(t);
    }
    play(&[(0.0, walk(STOP - 0.1)), (0.35, base), (9.0, base)], t - STOP + 0.1)
}

// The one on springs.

/// Never quite on the ground.
fn spring_wait(t: f32) -> Pose {
    let (a, b) = ((t * 2.6).sin(), (t * 5.2).sin().abs());
    eased(
        hold_club().with(|p| {
            p.feet =
                [Foot { at: v(0.16, 0.0, 0.09), yaw: 16.0, heel: 0.0 }, Foot { at: v(-0.16, 0.0, 0.05), yaw: -16.0, heel: 0.0 }];
            p.hips = v(0.022 * a, -0.025 + 0.012 * b, 0.0);
            p.hip.z = 2.4 * a;
            p.feet[0].heel = 9.0 * (-a).max(0.0);
            p.feet[1].heel = 9.0 * a.max(0.0);
            p.chest = v(4.0 * a, -2.0, -1.5 * a);
            p.grip = v(0.36, 0.98, 0.14);
            p.shaft = v(0.36, -0.82, 0.44).normalize();
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.095, 0.0, -0.02);
            p.hands[1].curl = 0.85;
            p.look = v(0.35 * (t * 0.6).sin(), 0.06, 1.0);
            p.face = face(&[(SMILE, 0.7), (BROWS, 0.25)]);
        }),
        [-0.033, -0.072, -0.010, 0.184, 0.501, -0.056, -0.259, -1.049, -0.941, 0.377, -0.137, 0.393],
        [-0.024, 0.001, 0.006, 0.0, 0.0, 0.0, -0.010, 0.009, 0.023, -0.071, 0.018, -0.044, 0.044],
    )
}

fn both_up(sway: f32) -> Pose {
    eased(
        spring_wait(0.0).with(|p| {
            p.hips = v(0.03 * sway, -0.02, 0.0);
            p.hip.z = 3.0 * sway;
            p.chest = v(8.0 * sway, -9.0, 4.0 * sway);
            p.hands[1] = fist(v(-0.38, 1.80, 0.08), v(-0.10, 1.0, 0.0));
            p.grip = v(0.38, 1.66, 0.06);
            p.shaft = v(0.74, 0.67, 0.06).normalize();
            p.club_face = v(-0.10, 0.0, 1.0);
            p.look = v(0.20 * sway, 0.22, 1.0);
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.8), (BROWS, 0.6)]);
        }),
        [-0.052, -0.080, 0.055, -0.208, -0.243, -0.222, 0.203, 0.100, 1.525, -1.132, -0.686, 0.545],
        [-0.001, -0.005, -0.011, 0.037, 0.035, 0.176, -0.026, 0.075, 0.176, 0.705, 0.056, 0.296, -0.046],
    )
}

/// Up, and up, and up again.
fn boing(t: f32) -> Pose {
    const UP: f32 = 0.45;
    const EACH: f32 = 0.48;
    let base = spring_wait(0.0);
    if t < UP {
        return play(&[(0.0, base), (0.20, outside(SPRING)), (UP, both_up(0.0).with(|p| p.hips.y = -0.09))], t);
    }
    let u = t - UP;
    if u < EACH * 4.0 {
        let (n, k) = ((u / EACH).floor(), (u / EACH).fract());
        let side = if n as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let air = bump((k - 0.18) / 0.64);
        return both_up(0.0).with(|p| {
            p.root.y = 0.17 * air;
            p.hips.y = -0.09 + 0.08 * air;
            p.chest.x = 10.0 * side * bump(k);
            p.chest.z = 4.0 * side * bump(k);
            p.look.x = 0.25 * side * bump(k);
            for f in &mut p.feet {
                f.heel = 44.0 * air;
            }
        });
    }
    let keys = [
        (0.0, both_up(0.0).with(|p| p.hips.y = -0.09)),
        (0.30, both_up(0.0)),
        (0.60, outside(SPRING)),
        (1.05, base),
        (9.0, base),
    ];
    play(&keys, u - EACH * 4.0)
}

/// Down on both knees, because the legs have gone. Up again, because the rest has not.
fn knees(t: f32) -> Pose {
    let base = spring_wait(0.0);
    let gape = eased(
        base.with(|p| {
            p.hips.y = -0.06;
            p.look = v(0.0, 0.05, 1.0);
            p.face = face(&[(SURPRISE, 0.9), (JAW, 0.7), (BROWS, 0.8)]);
        }),
        [0.023, -0.014, -0.013, 0.122, 0.165, 0.193, -0.504, 0.258, 0.408, 0.273, -0.281, 0.273],
        [-0.030, 0.013, 0.050, -0.130, 0.150, -0.009, 0.056, -0.161, -0.044, 0.018, -0.022, -0.249, -0.027],
    );
    let down = eased(
        base.with(|p| {
            p.hips = v(0.0, -0.47, -0.02);
            p.hip = v(0.0, 6.0, 0.0);
            p.chest = v(0.0, -4.0, 0.0);
            p.feet = [
                Foot { at: v(0.19, 0.03, -0.42), yaw: 0.0, heel: 80.0 },
                Foot { at: v(-0.19, 0.03, -0.42), yaw: 0.0, heel: 80.0 },
            ];
            p.hands[1] = open(v(-0.50, 1.10, 0.30), v(0.2, 0.8, 0.5), v(-0.5, 0.3, 0.8));
            p.grip = v(0.56, 1.06, 0.20);
            p.shaft = v(0.94, 0.10, 0.28).normalize();
            p.face = face(&[(LAUGH, 0.9), (JAW, 0.8), (BROWS, 0.8)]);
        }),
        [-0.036, -0.040, -0.004, -0.242, 0.386, -0.391, 0.214, -0.121, 0.442, 1.355, -1.280, -0.368],
        [0.0; 13],
    );
    let sky = eased(
        down.with(|p| {
            p.chest = v(0.0, -12.0, 0.0);
            p.look = v(0.0, 0.42, 0.95);
            p.hands[1] = open(v(-0.56, 1.34, 0.16), v(0.1, 0.6, 0.8), v(-0.5, 0.8, 0.2));
            p.face = face(&[(LAUGH, 1.0), (JAW, 1.0), (0, 0.7), (1, 0.7)]);
        }),
        [0.024, -0.012, 0.012, 0.163, 0.072, 0.102, -0.429, -0.246, 0.102, -0.115, -0.014, 0.150],
        [-0.003, 0.010, 0.004, -0.021, -0.009, -0.007, -0.129, -0.045, 0.072, 0.319, 0.257, 0.032, 0.014],
    );
    const DOWN: f32 = 2.45;
    if t < DOWN {
        return play(&[(0.0, base), (0.25, gape), (0.60, gape), (1.05, down), (1.45, sky), (2.15, sky), (DOWN, down)], t);
    }
    play(
        &[
            (0.0, down),
            (0.55, outside(SPRING)),
            (0.85, both_up(0.0)),
            (1.25, both_up(1.0)),
            (1.65, both_up(-1.0)),
            (2.1, both_up(0.0)),
            (2.5, outside(SPRING)),
            (2.9, base),
            (9.0, base),
        ],
        t - DOWN,
    )
}

/// A quick fist and a grin that would not fit on a stamp.
fn grin(t: f32) -> Pose {
    let base = spring_wait(0.0);
    let up = eased(
        base.with(|p| {
            p.hands[1] = fist(v(-0.34, 1.40, 0.32), v(0.0, 1.0, 0.1));
            p.face = face(&[(SMILE, 1.0), (BROWS, 0.6)]);
        }),
        [0.026, 0.166, 0.084, -0.660, 0.743, -0.032, -0.393, 0.632, -0.831, -0.329, 0.544, -2.292],
        [0.004, 0.002, 0.003, 0.005, 0.0, 0.013, -0.024, -0.001, -0.029, 0.053, -0.001, 0.050, -0.003],
    );
    let pull = eased(
        up.with(|p| {
            p.hands[1] = fist(v(-0.38, 1.20, 0.28), v(0.0, 0.8, 0.5));
            p.hips.y = -0.06;
            p.chest = v(-7.0, 7.0, 0.0);
            p.feet[1].heel = 18.0;
            p.face = face(&[(LAUGH, 0.7), (JAW, 0.4), (BROWS, 0.3)]);
        }),
        [0.104, 0.175, 0.011, -0.328, 0.668, -0.146, -0.918, 1.741, -0.237, 2.060, -0.074, -0.705],
        [-0.002, -0.003, -0.001, 0.005, 0.003, -0.029, 0.021, 0.007, -0.013, 0.006, -0.015, 0.028, 0.004],
    );
    play(&[(0.0, base), (0.25, up), (0.40, pull), (0.60, up), (0.76, pull), (1.05, pull), (1.6, base), (9.0, base)], t)
}

fn shrugs(t: f32) -> Pose {
    let base = spring_wait(0.0);
    let up = eased(
        base.with(|p| {
            p.hands[1] = open(v(-0.46, 1.12, 0.28), v(0.1, 1.0, 0.1), v(-0.7, 0.1, 0.7));
            p.tilt = 8.0;
            p.face = face(&[(SMIRK, 0.6), (BROWS, 0.7), (SMILE, 0.4)]);
        }),
        [0.001, 0.281, 0.087, -0.823, 0.952, -0.295, -2.155, 0.739, -1.168, 0.732, 1.125, -1.467],
        [-0.002, 0.0, -0.001, 0.020, -0.071, -0.017, 0.045, 0.006, -0.005, 0.087, -0.005, -0.099, -0.014],
    );
    play(&[(0.0, base), (0.4, up), (1.0, up), (1.6, base), (9.0, base)], t)
}

/// A hand on the cap, and then he has to laugh at himself. `k` 1 takes him right down.
fn oh_no(t: f32, k: f32) -> Pose {
    let base = spring_wait(0.0);
    let wide = eased(
        base.with(|p| {
            p.hands[1] =
                Hand { at: v(-0.42, 1.52, 0.26), palm: v(0.6, -0.6, 0.0), fingers: v(-0.1, 0.5, 0.8), curl: 0.2, ..default() };
            p.face = face(&[(SURPRISE, 0.6), (JAW, 0.5)]);
        }),
        [0.051, -0.069, 0.045, -0.070, 0.426, -0.007, -0.507, -0.300, 1.255, 0.234, -0.132, 0.768],
        [0.020, -0.013, 0.026, -0.169, 0.035, -0.082, -0.273, 0.064, -0.185, -0.725, 0.787, 0.431, -0.019],
    );
    let head = eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.085, 1.775, 0.0),
                palm: v(0.25, -1.0, 0.0),
                fingers: v(0.85, 0.35, -0.25),
                curl: 0.25,
                ..default()
            };
            p.hips.y = -0.03 - 0.05 * k;
            p.chest = v(0.0, 2.0 + 8.0 * k, 0.0);
            p.look = v(0.15, 0.04 - 0.20 * k, 1.0);
            p.face = face(&[(SAD, 0.8), (SURPRISE, 0.4), (JAW, 0.35)]);
        }),
        [0.054, -0.006, -0.015, -0.501, 0.269, -0.011, 0.034, -0.091, -1.032, 0.428, 1.252, -0.907],
        [0.033, 0.035, -0.082, -0.718, -0.024, 1.021, -0.125, -0.951, -0.633, -0.170, 0.164, 1.034, 0.011],
    );
    // Down on to the cap from above.
    let over = eased(
        head.with(|p| {
            p.hands[1].at = v(-0.22, 1.90, 0.12);
            p.hands[1].palm = v(0.5, -0.9, 0.0);
            p.hands[1].fingers = v(0.5, 0.5, 0.5);
        }),
        [0.0, 0.0, 0.0, -0.111, 0.306, -0.043, -0.273, -0.270, 0.331, -0.327, 0.297, -0.230],
        [0.035, 0.009, -0.016, -0.346, 0.261, -0.257, 0.615, -0.406, -0.439, 0.223, 0.277, -0.163, 0.0],
    );
    let rueful = eased(
        base.with(|p| {
            p.chest = v(0.0, 5.0, 0.0);
            p.look = v(-0.20, -0.22, 1.0);
            p.tilt = 7.0;
            p.face = face(&[(SMIRK, 0.9), (SAD, 0.3), (BROWS, 0.4)]);
        }),
        [0.052, 0.255, 0.128, -0.077, 0.854, 0.771, -0.688, -1.605, -2.090, 2.919, 3.157, -2.346],
        [0.042, -0.021, -0.006, 0.0, 0.0, 0.0, -0.347, -0.090, 0.015, -0.448, -0.527, 0.130, 0.059],
    );
    let long = 1.0 + 0.7 * k;
    let keys = [
        (0.0, base),
        (0.26, wide),
        (0.48, over),
        (0.66, head),
        (0.60 + long, head),
        (0.78 + long, over),
        (1.02 + long, wide.with(|p| p.face = face(&[(SAD, 0.5)]))),
        (1.40 + long, rueful),
        (2.00 + long, rueful),
        (2.50 + long, base),
        (9.0, base),
    ];
    play(&keys, t)
}

/// Two hops to shake everything loose.
fn hops(t: f32) -> Pose {
    let base = spring_wait(0.0);
    let k = (t / 0.45).fract();
    let on = smooth(t / 0.2) * smooth((1.65 - t) / 0.3);
    let air = bump((k - 0.2) / 0.6) * on;
    base.with(|p| {
        p.root.y = 0.07 * air;
        p.hips.y = -0.025 - 0.04 * on * (1.0 - air);
        p.hips.x = 0.0;
        for f in &mut p.feet {
            f.heel = 34.0 * air;
        }
        let wave = (t * 13.0).sin() * on;
        let out = eased(
            p.with(|q| q.hands[1] = open(v(-0.44, 0.98 + 0.05 * wave, 0.20), v(0.3, -0.9, 0.1), v(-0.3, -0.3, 0.9))),
            [-0.003, -0.005, -0.001, 0.027, 0.030, 0.028, -0.243, -0.017, 0.295, 0.015, 0.016, -0.074],
            [0.0, 0.002, 0.0, 0.019, -0.009, 0.010, 0.024, -0.003, 0.017, 0.035, 0.070, -0.035, -0.004],
        );
        *p = p.mix(&out, on);
        p.chest.x = 4.0 * wave;
        p.face = face(&[(SMILE, 0.8), (BROWS, 0.4)]);
    })
}

/// Skips in from the side and lands in front of everybody.
pub fn skip_in(t: f32) -> Pose {
    const STOP: f32 = 0.95;
    let base = spring_wait(0.0);
    let skip = |t: f32| {
        let to_go = 1.0 - t / STOP;
        let a = t * 9.5 + 0.6;
        eased(base, [-0.002, 0.001, -0.004, 0.042, 0.025, 0.106, -0.045, -0.141, 0.062, -0.157, -0.123, 0.103], [0.0; 13]).with(
            |p| {
                p.root = v(1.15 * to_go, 0.11 * (a * 2.0).sin().abs(), -0.20 * to_go);
                p.root_yaw = -50.0;
                p.hips = v(0.0, -0.05, 0.0);
                p.hip.y = 6.0;
                p.chest = v(8.0 * a.sin(), 4.0, 0.0);
                for s in 0..2 {
                    let a = a + s as f32 * PI;
                    p.feet[s] = Foot {
                        at: v(if s == 0 { 0.10 } else { -0.10 }, a.sin().max(0.0) * 0.22, 0.02 + a.cos() * 0.20),
                        yaw: 0.0,
                        heel: a.sin().max(0.0) * 46.0,
                    };
                }
                p.hands[1] = fist(v(-0.32, 1.08 + 0.05 * a.sin(), 0.18 + 0.12 * a.cos()), v(0.1, 0.5, 0.8));
                p.look = v(0.45, 0.06, 0.9);
                p.face = face(&[(SMILE, 1.0), (BROWS, 0.5)]);
            },
        )
    };
    let wave = |x: f32| {
        base.with(|p| {
            p.hands[1] = open(v(-0.42 + 0.05 * x, 1.66, 0.14), v(0.0, 0.0, 1.0), v(-0.10 + 0.35 * x, 1.0, 0.0));
            p.chest.z = 3.0 * x;
            p.face = face(&[(LAUGH, 0.8), (JAW, 0.4), (BROWS, 0.5)]);
        })
    };
    if t < STOP - 0.1 {
        return skip(t);
    }
    let land = eased(
        base.with(|p| {
            p.hips.y = -0.13;
            p.chest.y = 10.0;
            off_hip(p);
            p.face = face(&[(SMILE, 1.0), (BROWS, 0.5)]);
        }),
        [0.001, 0.0, -0.010, 0.155, 0.134, 0.100, 0.349, -0.105, -0.335, -0.069, 0.265, -0.011],
        [0.001, -0.001, 0.002, 0.012, 0.011, -0.018, -0.014, -0.004, -0.029, 0.008, 0.007, 0.020, 0.0],
    );
    play(
        &[
            (0.0, skip(STOP - 0.1)),
            (0.22, land),
            (0.50, wave(0.0)),
            (0.70, wave(1.0)),
            (0.90, wave(-1.0)),
            (1.25, base),
            (9.0, base),
        ],
        t - STOP + 0.1,
    )
}

// What the others ask for.

pub const STALK: Entrance = Entrance { long: 1.7, pose: stalk };
pub const SKIP: Entrance = Entrance { long: 2.1, pose: skip_in };

pub fn wait(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Prowl { prowl_wait(t) } else { spring_wait(t) }
}

pub fn portrait(style: SwingStyle) -> [f32; 11] {
    if style == SwingStyle::Prowl { face(&[(SMIRK, 0.7), (SMILE, 0.35)]) } else { face(&[(SMILE, 1.0), (BROWS, 0.25)]) }
}

pub fn feel(style: SwingStyle, f: Feeling, t: f32) -> Pose {
    match (style, f) {
        (SwingStyle::Prowl, Feeling::Record) => roars(t),
        (SwingStyle::Prowl, Feeling::Thrilled) => uppercut(t),
        (SwingStyle::Prowl, Feeling::Pleased) => quiet_fist(t),
        (SwingStyle::Prowl, Feeling::Calm) => one_nod(t),
        (SwingStyle::Prowl, Feeling::Cross) => stare(t, false),
        (SwingStyle::Prowl, Feeling::Furious) => stare(t, true),
        (_, Feeling::Record) => knees(t),
        (_, Feeling::Thrilled) => boing(t),
        (_, Feeling::Pleased) => grin(t),
        (_, Feeling::Calm) => shrugs(t),
        (_, Feeling::Cross) => oh_no(t, 0.0),
        (_, Feeling::Furious) => oh_no(t, 1.0),
    }
}

/// How long to stay with them after a shot, seconds.
pub fn stay(style: SwingStyle, f: Feeling) -> f32 {
    match (style, f) {
        (_, Feeling::Record) => 5.4,
        (SwingStyle::Prowl, Feeling::Furious) => 4.6,
        (SwingStyle::Prowl, Feeling::Thrilled) => 3.2,
        (_, Feeling::Furious | Feeling::Cross) => 3.6,
        (_, Feeling::Thrilled) => 3.8,
        (_, Feeling::Pleased) => 2.6,
        _ => 0.0,
    }
}

/// Before a shot: what he does first, if anything.
pub fn before(style: SwingStyle, g: &Game, reads: bool, first: bool, p: Pose) -> Option<Pose> {
    let u = g.clock;
    if g.club == Club::Putter {
        // Flat on his heels behind the line, the only one of the two who believes what he sees there.
        let k = smooth(u / 0.45) * smooth((2.6 - u) / 0.5);
        return (style == SwingStyle::Prowl && k > 0.0 && reads).then(|| style_c::crouch(p, k));
    }
    match style {
        SwingStyle::Prowl if first && u < 1.8 => Some(marks(u)),
        SwingStyle::Spring if first && u < LOOSE => Some(hops(u)),
        _ => None,
    }
}

const LOOSE: f32 = 1.8;

/// The same moves for the tests.
#[cfg(test)]
pub fn calls(style: SwingStyle) -> (&'static str, f32, fn(f32) -> Pose) {
    if style == SwingStyle::Prowl { ("marks", 1.8, marks) } else { ("hops", LOOSE, hops) }
}

pub fn show(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Prowl {
        return match t.rem_euclid(12.6) {
            u if u < 3.4 => prowl_wait(u),
            // To the side, where he points on the course, the page is.
            u if u < 5.2 => one_nod(u - 3.4),
            u if u < 8.6 => prowl_wait(u - 5.2),
            u if u < 10.4 => quiet_fist(u - 8.6),
            u => prowl_wait(u - 10.4),
        };
    }
    match t.rem_euclid(10.8) {
        u if u < 2.4 => spring_wait(u),
        u if u < 4.2 => hops(u - 2.4),
        u if u < 6.0 => spring_wait(u - 4.2),
        u if u < 7.8 => grin(u - 6.0),
        u if u < 9.0 => spring_wait(u - 7.8),
        u => shrugs(u - 9.0),
    }
}

/// Who comes along to watch, and what stands about.
pub fn layout(style: SwingStyle, hole: usize) -> Vec<(Thing, f32, f32)> {
    let mut all = vec![];
    if style == SwingStyle::Prowl {
        // Nobody brings more people, and nobody's people are quieter until it counts.
        for (i, id) in ["fan_08", "fan_05", "fan_11", "fan_01", "fan_09"].into_iter().enumerate() {
            let m = if (i + hole).is_multiple_of(4) { Manner::Rowdy } else { Manner::Polite };
            all.push((Thing::Fan(id, m), -6.4 - (i % 2) as f32 * 0.8, -0.2 - i as f32 * 1.05));
        }
        all.push((Thing::Fan("fan_04", Manner::Polite), 6.6, -3.4));
    } else {
        for (i, id) in ["fan_05", "fan_10", "fan_02"].into_iter().enumerate() {
            let m = if (i + hole).is_multiple_of(3) { Manner::Rowdy } else { Manner::Polite };
            all.push((Thing::Fan(id, m), -6.5 - (i % 2) as f32 * 0.8, -0.6 - i as f32 * 1.1));
        }
    }
    all.push((Thing::Bag, -2.15, -0.80));
    all
}
