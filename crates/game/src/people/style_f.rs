// SPDX-License-Identifier: Apache-2.0
//! The bridge engineer who steps into every ball, and the ice fisher who hardly moves at all.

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
use std::f32::consts::PI;

const DRIVE: bool = true;
const STILL: bool = false;

fn open(at: Vec3, palm: Vec3, fingers: Vec3) -> Hand {
    Hand { at, palm, fingers, curl: 0.12, ..default() }
}

fn bump(x: f32) -> f32 {
    (x.clamp(0.0, 1.0) * PI).sin()
}

/// Pose for a moment of the swing and how fast to reach it.
pub fn swing(st: &Stance, m: Motion, t: f32) -> Option<(Pose, f32)> {
    let drive = match st.style {
        SwingStyle::Drive => DRIVE,
        SwingStyle::Still => STILL,
        _ => return None,
    };
    let putt = st.club == Club::Putter;
    Some(match m {
        Motion::Wait | Motion::Feel(..) => (wait(st.style, t), 8.0),
        Motion::Address => (at_ball(st, drive, t), if drive { 8.0 } else { 5.0 }),
        Motion::Back(pull) if putt => (st.back(pull), 20.0),
        Motion::Flick(k, p) if putt => (st.down(k * 0.8, p), 55.0),
        Motion::Down(left, p) if putt => (st.down(0.8 + 0.2 * (1.0 - left / 0.14).clamp(0.0, 1.0), p), 70.0),
        Motion::Through(s, p) if putt => (st.through(s, p), 60.0),
        Motion::Back(pull) => (top(st, drive, pull), 20.0),
        Motion::Flick(k, p) => (strike(st, drive, k * 0.8, p), 55.0),
        Motion::Down(left, p) => (strike(st, drive, 0.8 + 0.2 * (1.0 - left / 0.09).clamp(0.0, 1.0), p), 70.0),
        Motion::Through(s, p) => (after(st, drive, s, p), if s < 1.4 { 95.0 } else { 12.0 }),
    })
}

fn at_ball(st: &Stance, drive: bool, t: f32) -> Pose {
    let putt = st.club == Club::Putter;
    st.address().with(|p| {
        if drive {
            let b = if putt { 0.25 } else { 1.0 };
            p.hips.x += 0.010 * b * (t * 2.1).sin();
            p.face = face(&[(ANGRY, 0.15), (SMIRK, 0.25)]);
        } else {
            p.face = face(&[(BROWS, 0.10)]);
        }
    })
}

/// How much of a full turn is enough for him.
const SHORT: f32 = 0.5;

/// The front foot goes up on its toes, ready to come down when the ball is hit.
fn drawn(p: &mut Pose, k: f32) {
    p.feet[0].heel += 30.0 * k;
}

fn top(st: &Stance, drive: bool, pull: f32) -> Pose {
    if !drive {
        return st.back(pull * SHORT);
    }
    let k = smooth((pull - 0.35) / 0.6);
    st.back(pull).with(|p| {
        drawn(p, k);
        p.face = face(&[(ANGRY, 0.15 + 0.25 * k), (BROWS, 0.15)]);
    })
}

fn strike(st: &Stance, drive: bool, k: f32, power: f32) -> Pose {
    if !drive {
        return st.down(k, power * SHORT).with(|p| p.face = face(&[(ANGRY, 0.15)]));
    }
    let hard = smooth((power - 0.35) / 0.6);
    st.down(k, power).with(|p| {
        drawn(p, hard * (1.0 - smooth(k / 0.55)));
        p.feet[0].at.y += 0.035 * bump(k / 0.55) * hard;
        p.face = face(&[(ANGRY, 0.55), (JAW, 0.15)]);
    })
}

/// How long she stays as she is, in case somebody has a camera.
const HELD: f32 = 1.1;

fn after(st: &Stance, drive: bool, t: f32, power: f32) -> Pose {
    if !drive {
        return st.through(t, power * SHORT).with(|p| p.face = face(&[]));
    }
    const FROM: f32 = 0.95;
    let t = if t < FROM { t } else { FROM + (t - FROM - HELD).max(0.0) };
    st.through(t, power).with(|p| {
        let k = smooth((t - 0.1) / 0.3);
        p.look.y += 0.08 * k;
        p.face = face(&[(SMILE, 0.45 * k), (SMIRK, 0.25 * k), (BROWS, 0.2 * k)]);
    })
}

// The engineer.

fn drive_wait(t: f32) -> Pose {
    let slow = (t * 0.7).sin();
    let p = hold_club().with(|p| {
        p.feet = [Foot { at: v(0.16, 0.0, 0.10), yaw: 18.0, heel: 0.0 }, Foot { at: v(-0.14, 0.0, 0.05), yaw: -16.0, heel: 0.0 }];
        p.hips = v(-0.012 + 0.008 * slow, -0.014, 0.0);
        p.hip.z = -2.0 + slow;
        p.chest = v(3.0 * slow, -2.0 + (t * 1.3).sin(), 0.0);
        p.grip = v(0.36, 0.98, 0.14);
        p.shaft = v(0.36, -0.82, 0.44).normalize();
        p.hands[1] = hip_hand(1);
        p.hands[1].at += v(-0.095, 0.0, -0.02);
        p.hands[1].curl = 0.85;
        p.look = v(0.30 * (t * 0.41).sin(), 0.06, 1.0);
        p.face = face(&[(SMILE, 0.4), (BROWS, 0.15)]);
    });
    eased(
        p,
        [0.101, -0.032, 0.048, -0.297, -0.301, 0.139, -0.852, 1.117, -1.024, -0.562, 0.566, 0.712],
        [-0.017, -0.001, 0.009, -0.509, -0.304, 0.138, 0.257, 0.043, -0.036, 0.0, 0.0, 0.0, 0.0],
    )
}

/// From the hip into the open, past the trousers.
fn free(p: &mut Pose) {
    p.hands[1] = fist(v(-0.42, 1.06, 0.24), v(0.1, 0.5, 0.8));
}

fn club_out(base: Pose) -> Pose {
    let p = base.with(|p| {
        p.hands[1] = fist(v(-0.42, 1.20, 0.26), v(0.0, 0.8, 0.5));
        p.grip = v(0.52, 1.20, 0.26);
        p.shaft = v(0.90, 0.05, 0.42).normalize();
    });
    eased(
        p,
        [0.015, 0.013, 0.001, -0.139, 0.469, -0.520, 0.086, -0.049, -0.252, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, -0.002, 0.035, -0.029, -0.139, -0.034, 0.042, 0.090, -0.115, 0.066, 0.0],
    )
}

/// The club up for the stand. `k` is how far up.
fn raised(k: f32) -> Pose {
    let base = drive_wait(0.0);
    let high = base.with(|p| {
        p.grip = v(0.38, 1.66, 0.06);
        p.shaft = v(0.60, 0.79, 0.06).normalize();
        free(p);
        p.look = v(0.10, 0.20, 1.0);
        p.chest = v(0.0, -4.0, 0.0);
        p.face = face(&[(SMILE, 1.0), (BROWS, 0.5)]);
    });
    club_out(base).mix(
        &eased(
            high,
            [0.014, 0.023, 0.067, -0.846, 0.120, 0.163, -0.305, 1.098, 0.111, 0.277, 0.299, 0.932],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.132, -0.455, -0.299, 0.054, -0.443, 0.263, 0.0],
        ),
        k,
    )
}

/// A turn to `yaw` on two quick steps, `k` from 0 to 1.
fn turn_to(p: &mut Pose, from: f32, to: f32, k: f32) {
    p.root_yaw = from + (to - from) * smooth(k);
    for (s, f) in p.feet.iter_mut().enumerate() {
        let u = (k * 2.0 - s as f32).clamp(0.0, 1.0);
        f.at.y += 0.05 * bump(u);
        f.heel += 14.0 * bump(u);
    }
}

/// The club goes up to one side of the ground after the other, and nobody is left out.
fn all_round(t: f32) -> Pose {
    const UP: f32 = 0.75;
    const EACH: f32 = 0.95;
    let base = drive_wait(0.0);
    let glad = face(&[(LAUGH, 0.8), (JAW, 0.4), (BROWS, 0.5)]);
    if t < UP {
        return play(&[(0.0, base), (0.35, club_out(base)), (UP, raised(1.0).with(|p| p.face = glad))], t);
    }
    let u = t - UP;
    if u < EACH * 4.0 {
        let n = (u / EACH).floor();
        let k = ((u / EACH).fract() / 0.55).min(1.0);
        return raised(1.0).with(|p| {
            turn_to(p, n * 90.0, (n + 1.0) * 90.0, k);
            p.grip.y += 0.035 * bump(((u / EACH).fract() - 0.55) / 0.4);
            p.face = glad;
        });
    }
    play(&[(0.0, raised(1.0)), (0.40, club_out(base)), (0.85, base), (9.0, base)], u - EACH * 4.0)
}

/// Up to the left, up to the right, and a laugh.
fn salute(t: f32) -> Pose {
    let base = drive_wait(0.0);
    let to = |yaw: f32, lift: f32| {
        raised(1.0).with(|p| {
            p.chest.x = yaw;
            p.grip.y += lift;
            p.look.x = yaw * 0.014;
            p.face = face(&[(LAUGH, 0.7), (JAW, 0.3), (BROWS, 0.5)]);
        })
    };
    let keys = [
        (0.0, base),
        (0.35, club_out(base)),
        (0.75, to(20.0, 0.0)),
        (1.00, to(20.0, 0.03)),
        (1.25, to(20.0, 0.0)),
        (1.65, to(-18.0, 0.0)),
        (1.90, to(-18.0, 0.03)),
        (2.15, to(-18.0, 0.0)),
        (2.60, club_out(base)),
        (3.05, base),
        (9.0, base),
    ];
    play(&keys, t)
}

/// The short one, for a boundary in the second over.
fn half_salute(t: f32) -> Pose {
    let base = drive_wait(0.0);
    let up = raised(0.55);
    play(&[(0.0, base), (0.35, club_out(base)), (0.65, up), (1.05, up), (1.40, club_out(base)), (1.80, base), (9.0, base)], t)
}

fn nods(t: f32, deep: f32, base: Pose) -> Pose {
    base.with(|p| {
        p.look.y -= deep * bump(t / 1.0);
        p.chest.y += 4.0 * deep * bump(t / 1.0);
    })
}

/// Down on her heels, the club out over the grass, and a hand on the turf.
fn kneel(up: f32, x: f32) -> Pose {
    let p = drive_wait(0.0).with(|p| {
        p.hips = v(0.0, -0.44, -0.12);
        p.hip = v(0.0, 12.0, 0.0);
        p.chest = v(-4.0, 26.0, 0.0);
        p.feet[0].heel = 8.0;
        p.feet[1].heel = 34.0;
        p.grip = v(0.38, 0.74, 0.32);
        p.shaft = v(0.36, -0.22, 0.90).normalize();
        p.hands[1] = open(v(-0.18, 0.46 + up, 0.46), v(0.0, -1.0, 0.1), v(0.1, -0.15, 1.0));
        p.look = v(x, -0.62, 1.0);
        p.face = face(&[(FROWN, 0.5), (SURPRISE, 0.15)]);
    });
    eased(
        p,
        [-0.004, -0.007, 0.0, -0.136, 0.137, -0.069, -0.002, 0.014, -0.007, 0.006, 0.0, 0.0],
        [-0.001, 0.0, 0.0, 0.002, 0.004, -0.003, -0.002, -0.002, -0.004, 0.011, 0.010, -0.009, -0.035],
    )
}

/// Something must be wrong with the ground. She gets down to have a look at it.
fn inspect(t: f32, cross: bool) -> Pose {
    let base = drive_wait(0.0);
    let look = base.with(|p| {
        free(p);
        p.look = v(-0.25, -0.55, 1.0);
        p.chest = v(-6.0, 10.0, 0.0);
        p.face = face(&[(FROWN, 0.5), (BROWS, 0.3)]);
    });
    let look = eased(
        look,
        [0.023, -0.009, -0.011, -0.004, -0.002, -0.002, 0.001, 0.0, -0.004, -0.017, -0.009, -0.011],
        [0.0, 0.0, 0.0, -0.007, 0.003, 0.007, 0.003, 0.001, -0.001, -0.004, 0.006, -0.003, 0.0],
    );
    let end = if cross { 2.7 } else { 2.0 };
    let shake = |s: f32| {
        look.with(|p| {
            p.chest = v(0.0, 2.0, 0.0);
            p.look = v(0.28 * s, -0.10, 1.0);
            p.face = face(&[(FROWN, 0.6), (ANGRY, 0.35)]);
        })
    };
    let mut keys = vec![
        (0.0, base),
        (0.40, look),
        (0.70, look),
        (1.20, kneel(0.05, 0.10)),
        (1.35, kneel(0.0, -0.10)),
        (1.50, kneel(0.05, -0.15)),
        (1.65, kneel(0.0, -0.10)),
        (end, kneel(0.0, 0.15)),
        (end + 0.5, look),
    ];
    if cross {
        keys.extend([(end + 0.8, shake(1.0)), (end + 1.05, shake(-1.0)), (end + 1.30, shake(0.6))]);
    }
    let u = keys.last().map_or(0.0, |k| k.0);
    keys.extend([(u + 0.5, base), (u + 9.0, base)]);
    play(&keys, t)
}

/// The club hangs from two fingers, and whatever does not stand straight is found out.
fn plumb(t: f32) -> Pose {
    let base = drive_wait(0.0);
    let hang = |s: f32| {
        base.with(|p| {
            free(p);
            p.grip = v(0.30, 1.50, 0.50);
            p.shaft = v(0.05 * s, -1.0, 0.02).normalize();
            p.baton = 1.0;
            p.look = v(0.18, 0.04, 1.0);
            p.tilt = 5.0;
            p.face = face(&[(1, 0.9), (SMIRK, 0.3)]);
        })
    };
    let hang = |s: f32| {
        eased(
            hang(s),
            [-0.032, 0.010, 0.019, 0.563, -0.042, -0.279, 0.781, -0.507, 0.396, 0.013, -0.059, 0.837],
            [0.011, -0.004, 0.013, -0.031, -0.235, 0.052, -0.087, -0.305, 0.146, -0.449, 0.052, 0.078, 0.185],
        )
    };
    let out = club_out(base).with(|p| {
        p.grip = v(0.46, 1.25, 0.36);
        p.shaft = v(0.40, -0.80, 0.44).normalize();
    });
    let out = eased(out, [-0.006, -0.083, -0.031, -1.088, 0.723, 0.445, 0.686, -0.207, -0.086, 0.694, 0.100, 0.176], [0.0; 13]);
    play(
        &[
            (0.0, base),
            (0.30, out),
            (0.60, hang(1.0)),
            (0.85, hang(-0.5)),
            (1.05, hang(0.0)),
            (1.30, hang(0.0)),
            (1.58, out),
            (PLUMB, base),
            (9.0, base),
        ],
        t,
    )
}

const PLUMB: f32 = 2.0;

/// Where there is no room to the sides, the club only goes up before her.
fn lifts(t: f32) -> Pose {
    let base = drive_wait(0.0);
    let to = |high: f32| {
        base.with(|p| {
            p.grip = v(0.38, 1.10 + 0.14 * high, 0.36 - 0.10 * high);
            p.shaft = v(0.18, 0.45 + 0.53 * high, 0.86 - 0.80 * high).normalize();
            p.look = v(0.12, 0.10, 1.0);
            p.face = face(&[(SMILE, 0.9), (BROWS, 0.4)]);
        })
    };
    let (fore, up) = (
        eased(to(0.0), [0.025, -0.031, 0.003, 0.144, -0.078, -0.037, 0.084, 0.345, -0.064, 0.301, -0.165, -0.081], [0.0; 13]),
        eased(to(1.0), [0.003, 0.005, 0.011, -0.029, -0.065, 0.010, -0.108, 0.271, 0.160, -0.170, -0.274, -0.119], [0.0; 13]),
    );
    play(&[(0.0, base), (0.40, fore), (0.70, up), (1.10, up), (1.40, fore), (1.80, base), (9.0, base)], t)
}

/// Walks out to the middle as if the whole ground had waited for it.
pub fn walk_out(t: f32) -> Pose {
    const STOP: f32 = 1.05;
    let base = drive_wait(0.0);
    let walk = |t: f32| {
        stride(base, t, STOP, 6.1, 0.95, 0.24).with(|p| {
            p.hands[1] = fist(v(-0.34, 1.00, 0.16 + 0.10 * (t * 6.1).cos()), v(0.1, 0.4, 0.9));
            p.face = face(&[(SMILE, 0.6), (BROWS, 0.2)]);
        })
    };
    if t < STOP {
        return walk(t);
    }
    let there = base.with(free);
    play(
        &[
            (0.0, walk(STOP)),
            (0.20, there),
            (0.43, club_out(base)),
            (0.70, raised(1.0)),
            (0.85, raised(1.0)),
            (1.12, club_out(base)),
            (1.44, base),
            (9.0, base),
        ],
        t - STOP,
    )
}

/// Steps from the side, `way` metres, until `stop`.
fn stride(base: Pose, t: f32, stop: f32, beat: f32, way: f32, step: f32) -> Pose {
    let to_go = 1.0 - (t / stop).min(1.0);
    let on = smooth(to_go / 0.25);
    base.with(|p| {
        p.root = v(way * to_go, 0.0, -0.15 * to_go);
        p.root_yaw = -55.0 * on;
        p.hips.y = -0.03;
        for s in 0..2 {
            let a = t * beat + s as f32 * PI;
            let walk = Foot {
                at: v(if s == 0 { 0.10 } else { -0.10 }, a.sin().max(0.0) * 0.09 * on, 0.04 + a.cos() * step * on),
                yaw: 0.0,
                heel: a.sin().max(0.0) * 26.0 * on,
            };
            let f = p.feet[s];
            p.feet[s] = Foot { at: f.at.lerp(walk.at, on), yaw: f.yaw + (walk.yaw - f.yaw) * on, heel: walk.heel };
        }
        p.look = v(0.45 * on, 0.06, 0.9);
    })
}

// The fisher.

fn still_wait(t: f32) -> Pose {
    let p = hold_club().with(|p| {
        p.feet = [Foot { at: v(0.16, 0.0, 0.08), yaw: 16.0, heel: 0.0 }, Foot { at: v(-0.16, 0.0, 0.06), yaw: -16.0, heel: 0.0 }];
        p.hips = v(0.0, -0.018, 0.0);
        p.chest = v(0.0, 3.0 + 0.8 * (t * 0.9).sin(), 0.0);
        p.grip = v(0.36, 0.98, 0.14);
        p.shaft = v(0.25, -0.85, 0.46).normalize();
        p.hands[1].at = v(-0.37, 0.82, 0.10);
        p.look = v(0.16 * (t * 0.17).sin(), 0.0, 1.0);
        p.face = face(&[(BROWS, 0.08)]);
    });
    eased(p, [0.014, -0.091, 0.033, -0.074, -0.488, 0.082, 0.016, 0.089, -0.145, -0.283, -0.317, 0.589], [0.0; 13])
}

/// One slow nod, or two when it was a day to remember.
fn nodding(t: f32, n: usize, deep: f32) -> Pose {
    const LONG: f32 = 1.3;
    let u = t - 0.9;
    let k = if u > 0.0 && u < n as f32 * LONG { bump((u / LONG).fract()) } else { 0.0 };
    still_wait(0.0).with(|p| {
        p.look.y -= 0.34 * deep * k;
        p.chest.y += 5.0 * deep * k;
        // The corners of the mouth hear about it last.
        p.face = face(&[(SMILE, 0.45 * deep * smooth((t - 1.6) / 0.8)), (BROWS, 0.25 * k)]);
    })
}

/// The sky has to be looked at as well.
fn weather(t: f32) -> Pose {
    let base = still_wait(0.0);
    let up = base.with(|p| {
        p.look = v(0.25, 0.42, 1.0);
        p.chest.y = -3.0;
    });
    play(&[(0.0, base), (0.7, up), (1.5, up.with(|p| p.look.x = -0.1)), (2.2, base), (9.0, base)], t)
}

/// Out with all that air.
fn sigh(t: f32) -> Pose {
    let base = still_wait(0.0);
    let full = base.with(|p| {
        p.chest.y = -3.0;
        p.hips.y = -0.010;
        p.look.y = 0.12;
    });
    let empty = base.with(|p| {
        p.chest.y = 11.0;
        p.hips.y = -0.035;
        p.look.y = -0.28;
        p.face = face(&[(SAD, 0.35), (JAW, 0.25)]);
    });
    play(&[(0.0, base), (0.9, full), (2.1, empty), (2.6, empty), (3.3, base), (9.0, base)], t)
}

/// When the stool stands, and when it is folded again.
const STOOL: (f32, f32) = (0.55, 5.35);

/// He sits down and waits until the anger has gone by. It always has.
fn sits(t: f32) -> Pose {
    let base = still_wait(0.0);
    let out = base.with(|p| {
        p.hands[1] = fist(v(-0.42, 1.06, 0.24), v(0.1, 0.5, 0.8));
        p.grip = v(0.48, 1.06, 0.26);
        p.shaft = v(0.62, -0.50, 0.60).normalize();
        p.look.y = -0.15;
    });
    let out = eased(
        out,
        [-0.001, 0.0, 0.001, -0.176, 0.103, 0.023, 0.012, 0.007, -0.006, 0.0, 0.0, 0.0],
        [0.004, -0.002, -0.002, -0.003, -0.002, 0.005, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    );
    let back = out.with(|p| {
        p.hips = v(0.0, -0.16, -0.14);
        p.hip = v(0.0, 14.0, 0.0);
        p.chest = v(0.0, 20.0, 0.0);
        p.look = v(0.0, -0.20, 1.0);
    });
    let back = eased(back, [0.019, -0.033, -0.013, 0.064, 0.021, 0.043, 0.020, 0.021, -0.004, 0.111, 0.045, 0.045], [0.0; 13]);
    // The club is held out over the grass like a rod over the ice.
    let seat = |dip: f32| {
        base.with(|p| {
            p.hips = v(0.0, -0.43, -0.25);
            p.hip = v(0.0, 4.0, 0.0);
            p.chest = v(0.0, 10.0, 0.0);
            p.feet =
                [Foot { at: v(0.20, 0.0, 0.22), yaw: 12.0, heel: 0.0 }, Foot { at: v(-0.20, 0.0, 0.22), yaw: -12.0, heel: 0.0 }];
            p.grip = v(0.34, 0.86, 0.30);
            p.shaft = v(0.24, 0.10 + dip, 0.96).normalize();
            p.hands[1] = open(v(-0.22, 0.62, 0.22), v(0.1, -1.0, 0.1), v(0.15, -0.2, 1.0));
            p.look = v(0.16, -0.20, 1.0);
            p.face = face(&[(BROWS, 0.1)]);
        })
    };
    let seat = |dip: f32| {
        eased(
            seat(dip),
            [0.0, 0.0, 0.0, -0.240, 0.146, 0.069, -0.131, -0.070, 0.139, 0.156, 0.269, -0.279],
            [-0.049, 0.030, 0.027, -0.033, -0.028, -0.015, 0.014, 0.074, -0.018, 0.0, 0.0, -0.001, 0.0],
        )
    };
    let keys = [
        (0.0, base),
        (0.55, out),
        (1.05, back),
        (1.65, seat(0.0)),
        (2.60, seat(0.0)),
        (2.85, seat(0.14)),
        (3.10, seat(0.0)),
        (3.90, seat(0.0)),
        (4.15, seat(0.14)),
        (4.40, seat(0.0)),
        (4.90, back),
        (5.40, out),
        (5.90, base),
        (19.0, base),
    ];
    play(&keys, t)
}

/// How much of his stool is there, seconds into a feeling.
pub fn stool_up(f: Feeling, t: f32) -> f32 {
    if f != Feeling::Furious {
        return 0.0;
    }
    smooth((t - STOOL.0) / 0.25) * smooth((STOOL.1 - t) / 0.25)
}

/// Two taps with the head of the club. Good ground answers.
fn taps(t: f32) -> Pose {
    let base = still_wait(0.0);
    let tap = |up: f32| {
        base.with(|p| {
            p.chest = v(2.0, 8.0, 0.0);
            p.look = v(0.28, -0.62, 1.0);
            p.grip = v(0.36, 0.93 + 0.14 * up, 0.30);
            p.shaft = v(0.12, -0.90, 0.30).normalize();
        })
    };
    let tap = |up: f32| {
        eased(
            tap(up),
            [0.002, -0.032, 0.011, -0.051, -0.031, 0.250, 0.545, -0.277, 0.059, 0.472, 0.164, 0.074],
            [-0.022, -0.015, -0.008, 0.009, -0.021, -0.094, -0.022, 0.009, -0.195, -0.298, 0.043, -0.273, 0.002],
        )
    };
    let listen = base.with(|p| {
        p.tilt = 7.0;
        p.look = v(0.20, -0.25, 1.0);
        p.face = face(&[(BROWS, 0.35)]);
    });
    play(
        &[
            (0.0, base),
            (0.30, tap(1.0)),
            (0.45, tap(0.0)),
            (0.70, tap(1.0)),
            (0.85, tap(0.0)),
            (1.10, tap(0.5)),
            (1.45, listen),
            (1.75, listen),
            (TAPS, base),
            (9.0, base),
        ],
        t,
    )
}

const TAPS: f32 = 2.1;

/// A rod that is only a club, a hole that is only grass, and all the time in the world.
fn jigs(t: f32) -> Pose {
    let base = still_wait(0.0);
    let rod = |dip: f32| {
        base.with(|p| {
            p.grip = v(0.36, 1.06, 0.34);
            p.shaft = v(-0.26, -0.10 + dip, 0.95).normalize();
            p.look = v(-0.05, -0.40, 1.0);
            p.chest.y = 6.0;
        })
    };
    let rod = |dip: f32| rod(dip);
    let mut keys = vec![(0.0, base), (0.6, rod(0.0))];
    for i in 0..3 {
        let u = 1.0 + i as f32 * 0.9;
        keys.extend([(u, rod(0.0)), (u + 0.22, rod(0.16)), (u + 0.48, rod(0.0))]);
    }
    keys.extend([(JIGS - 0.7, rod(0.0)), (JIGS, base), (19.0, base)]);
    play(&keys, t)
}

const JIGS: f32 = 4.4;

/// Comes in slowly, stands, looks, nods. That was the speech.
pub fn arrive(t: f32) -> Pose {
    const STOP: f32 = 1.25;
    let base = still_wait(0.0);
    if t < STOP {
        return stride(base, t, STOP, 5.0, 0.80, 0.18).with(|p| p.hands[1].at.z = 0.10 + 0.07 * (t * 5.0).cos());
    }
    nods(t - STOP - 0.1, 0.32, base)
}

/// Thin legs, a cloth seat. The origin is where he stands, and it is behind him.
pub fn stool(
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
    const HIGH: f32 = 0.37;
    let mut paint = |c: u32, rough: f32, metallic: f32| {
        mats.add(StandardMaterial { base_color: crate::ui::kit::hue(c), perceptual_roughness: rough, metallic, ..default() })
    };
    let (wood, cloth) = (paint(0xB98A55, 0.7, 0.0), paint(0x2F6F73, 0.9, 0.0));
    let at = v(0.0, 0.0, -0.27);
    let mut all = vec![(meshes.add(Cuboid::new(0.36, 0.022, 0.30)), cloth, Transform::from_translation(at + v(0.0, HIGH, 0.0)))];
    let mut rod = |a: Vec3, b: Vec3| {
        let t = Transform::from_translation((a + b) / 2.0 + at)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)));
        all.push((meshes.add(Capsule3d::new(0.011, a.distance(b))), wood.clone(), t));
    };
    for x in [-0.175, 0.175] {
        rod(v(x, 0.0, -0.15), v(x, HIGH, 0.15));
        rod(v(x, 0.0, 0.15), v(x, HIGH, -0.15));
    }
    for z in [-0.15, 0.15] {
        rod(v(-0.19, HIGH, z), v(0.19, HIGH, z));
        rod(v(-0.175, 0.02, z), v(0.175, 0.02, z));
    }
    all
}

// What the others ask for.

pub const WALK: Entrance = Entrance { long: 2.5, pose: walk_out };
pub const ARRIVE: Entrance = Entrance { long: 2.5, pose: arrive };

pub fn wait(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Drive { drive_wait(t) } else { still_wait(t) }
}

pub fn portrait(style: SwingStyle) -> [f32; 11] {
    if style == SwingStyle::Drive {
        face(&[(SMILE, 0.75), (SMIRK, 0.25), (BROWS, 0.25)])
    } else {
        face(&[(SMILE, 0.25), (BROWS, 0.15)])
    }
}

pub fn feel(style: SwingStyle, f: Feeling, t: f32) -> Pose {
    match (style, f) {
        (SwingStyle::Drive, Feeling::Record) => all_round(t),
        (SwingStyle::Drive, Feeling::Thrilled) => salute(t),
        (SwingStyle::Drive, Feeling::Pleased) => half_salute(t),
        (SwingStyle::Drive, Feeling::Calm) => nods(t - 0.2, 0.22, drive_wait(0.0)),
        (SwingStyle::Drive, Feeling::Cross) => inspect(t, false),
        (SwingStyle::Drive, Feeling::Furious) => inspect(t, true),
        (_, Feeling::Record) => nodding(t, 2, 1.0),
        (_, Feeling::Thrilled) => nodding(t, 1, 1.0),
        (_, Feeling::Pleased) => nodding(t, 1, 0.45),
        (_, Feeling::Calm) => weather(t),
        (_, Feeling::Cross) => sigh(t),
        (_, Feeling::Furious) => sits(t),
    }
}

/// How long to stay with them after a shot, seconds.
pub fn stay(style: SwingStyle, f: Feeling) -> f32 {
    match (style, f) {
        (SwingStyle::Drive, Feeling::Record) => 5.5,
        (SwingStyle::Drive, Feeling::Furious) => 4.6,
        (SwingStyle::Drive, Feeling::Thrilled) => 3.2,
        (SwingStyle::Drive, Feeling::Cross) => 3.2,
        (SwingStyle::Still, Feeling::Record) => 4.0,
        (SwingStyle::Still, Feeling::Furious) => 6.0,
        (SwingStyle::Still, Feeling::Cross) => 3.4,
        (_, Feeling::Thrilled) => 2.8,
        (_, Feeling::Pleased) => 2.4,
        _ => 0.0,
    }
}

/// Before a shot: what they do first, if anything.
pub fn before(style: SwingStyle, g: &Game, reads: bool, first: bool, p: Pose) -> Option<Pose> {
    let u = g.clock;
    if g.club == Club::Putter {
        let k = smooth(u / 0.45) * smooth((2.6 - u) / 0.5);
        return (style == SwingStyle::Drive && k > 0.0 && reads).then(|| style_c::crouch(p, k));
    }
    match style {
        SwingStyle::Drive if first && u < PLUMB => Some(plumb(u)),
        SwingStyle::Still if first && u < TAPS => Some(taps(u)),
        _ => None,
    }
}

/// The same moves for the tests.
#[cfg(test)]
pub fn calls(style: SwingStyle) -> (&'static str, f32, fn(f32) -> Pose) {
    if style == SwingStyle::Drive { ("plumb", PLUMB, plumb) } else { ("taps", TAPS, taps) }
}

pub fn show(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Drive {
        return match t.rem_euclid(11.6) {
            u if u < 2.8 => drive_wait(u),
            u if u < 4.8 => plumb(u - 2.8),
            u if u < 7.6 => drive_wait(u - 4.8),
            u if u < 9.4 => lifts(u - 7.6),
            u => drive_wait(u - 9.4),
        };
    }
    match t.rem_euclid(13.2) {
        u if u < 3.0 => still_wait(u),
        u if u < 7.4 => jigs(u - 3.0),
        u if u < 9.8 => nodding(u - 7.4, 1, 0.45),
        u if u < 12.1 => weather(u - 9.8),
        u => still_wait(u - 12.1),
    }
}

/// Who comes along to watch, and what stands about.
pub fn layout(style: SwingStyle, hole: usize) -> Vec<(Thing, f32, f32)> {
    let mut all = vec![];
    if style == SwingStyle::Drive {
        // Half the Sunday team.
        for (i, id) in ["fan_08", "fan_05", "fan_12"].into_iter().enumerate() {
            let m = if (i + hole).is_multiple_of(3) { Manner::Rowdy } else { Manner::Polite };
            all.push((Thing::Fan(id, m), -6.4 - (i % 2) as f32 * 0.9, -0.3 - i as f32 * 1.1));
        }
        all.push((Thing::Bag, -2.15, -0.80));
    } else {
        all.push((Thing::Dog, -2.15, -0.80));
        // They have sat beside each other for thirty winters and see no reason to stand closer.
        all.push((Thing::Fan("fan_01", Manner::Polite), -6.6, -0.9));
        all.push((Thing::Fan("fan_02", Manner::Polite), -7.4, -3.0));
    }
    all
}
