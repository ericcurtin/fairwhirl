// SPDX-License-Identifier: Apache-2.0
//! The ferry captain and the clock repairer's apprentice: how they swing, wait, win and lose,
//! and what they keep beside them.

use super::{
    act::felt,
    moves::*,
    rig::{Foot, Hand, Pose, Skeleton, Solved, play},
    style_aria, style_f,
};
use crate::{
    app::{Book, Play, Round, Screen, Stage},
    play::{Feeling, Game, Moment, Motion},
};
use bevy::{math::Affine3A, prelude::*};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::{Club, Surface, swing::Contact};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub struct StylePlugin;

impl Plugin for StylePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, make).add_systems(Update, (sounds, swing_props).run_if(in_state(Screen::Play)));
    }
}

// The swings.

/// How little his shoulders close round the club.
const BROAD: f32 = 0.85;

/// Low, short and into the wind.
pub fn punch_address(st: &Stance, p: &mut Pose) {
    let wedge = st.club.is_wedge();
    p.broad = if wedge { 1.0 } else { 0.95 };
    if st.club == Club::Putter {
        p.hips.z -= 0.03;
        p.feet[0].at.x += 0.06;
        p.feet[1].at.x -= 0.06;
        p.hands[0].elbow.x += 0.2;
        p.hands[1].elbow.x -= 0.2;
        return;
    }
    // The elbow stays clear of a full figure, but not where the ball lies far above or below.
    let level = 1.0 - ((st.ball.y.abs() - 0.03) / 0.08).clamp(0.0, 1.0);
    p.hands[0].elbow.x += if st.club.is_wood() { 0.9 } else { 1.1 } * level;
    p.hands[1].elbow.x += if wedge { 0.2 } else { 0.0 };
    p.chest.x -= 4.0 - 8.0 * ((st.ball.y - 0.12) / 0.1).clamp(0.0, 1.0);
    p.feet[0].at.x += 0.02;
    p.feet[1].at.x -= 0.02;
    p.feet[0].yaw -= if wedge { 10.0 } else { 6.0 };
    p.hips.z -= if wedge { 0.04 } else { 0.032 };
    p.hips.y += (-st.ball.y).clamp(0.0, 0.1) * 0.1;
    st.at_ball(p, st.ball.x + st.ahead() + if wedge { 0.01 } else { 0.03 });
}

pub fn punch(st: &Stance, n: usize) -> Pose {
    let a = st.address();
    let set = |hips: Vec3, hip: Vec3, chest: Vec3, grip: Vec3, shaft: Vec3| {
        a.with(|p| {
            p.hips = hips - v(0.0, 0.01 + if n < 7 { st.dip + st.low() } else { 0.0 }, 0.0);
            p.hip = hip;
            p.chest = v(chest.x, chest.y + st.lean - 34.0, chest.z);
            p.grip = grip;
            p.shaft = shaft.normalize();
            p.club_face = st.face(p.shaft);
            p.taut = 1.0;
            p.flat = 1.0;
            // Moving, her shoulders close round the club.
            p.broad = 0.0;
        })
    };
    let trail = |p: &mut Pose, heel: f32, yaw: f32| {
        p.feet[1].heel = heel;
        p.feet[1].yaw = yaw;
    };
    match n {
        1 => a,
        2 => set(v(0.02, -0.06, -0.10), v(-8.0, 19.0, 0.0), v(-28.0, 35.0, -3.0), v(-0.32, 0.82, 0.36), v(-0.98, -0.10, 0.10)),
        3 => set(v(0.02, -0.06, -0.09), v(-18.0, 18.0, 0.0), v(-52.0, 35.0, -2.0), v(-0.50, 0.98, 0.28), v(-0.70, 0.66, -0.20)),
        4 => set(v(0.02, -0.06, -0.085), v(-28.0, 17.0, 0.0), v(-70.0, 34.0, 0.0), v(-0.50, 1.18, 0.20), v(-0.12, 0.96, -0.26)),
        5 => set(v(0.07, -0.075, -0.08), v(2.0, 19.0, -2.0), v(-44.0, 36.0, -3.0), v(-0.43, 1.02, 0.24), v(-0.34, 0.86, -0.42)),
        6 => set(v(0.10, -0.07, -0.07), v(24.0, 17.0, -3.0), v(-12.0, 37.0, -7.0), v(-0.12, 0.83, 0.30), v(-0.97, 0.12, -0.10))
            .with(|p| trail(p, 6.0, -8.0)),
        7 => {
            let mut p = set(v(0.12, -0.05, -0.07), v(36.0, 13.0, -2.0), v(12.0, 36.0, -8.0), Vec3::ZERO, Vec3::NEG_Y);
            // The hands lead, the ball stays down.
            p.taut = 0.0;
            p.hands[1].elbow = v(0.0, -0.8, 0.0);
            p.hips.y -= st.sink + st.low();
            st.meet(&mut p, st.ball.x + st.ahead() + 0.08, st.lift(), 0.0);
            trail(&mut p, 12.0, -4.0);
            p
        }
        8 => set(v(0.14, -0.05, -0.07), v(50.0, 11.0, 0.0), v(38.0, 34.0, -8.0), v(0.45, 0.85, 0.43), v(0.55, -0.66, 0.52))
            .with(|p| trail(p, 24.0, 6.0)),
        // Arms long, hands no higher than the belt, the club out over the grass like a tiller.
        _ => set(v(0.16, -0.05, -0.05), v(62.0, 8.0, 0.0), v(66.0, 27.0, -4.0), v(0.66, 1.04, 0.20), v(0.93, -0.34, 0.06)).with(
            |p| {
                trail(p, 38.0, 24.0);
                p.look = v(0.95, 0.04, 0.30);
                p.feet[0].yaw = 34.0;
                p.face = face(&[(SMIRK, 0.4), (SMILE, 0.3)]);
            },
        ),
    }
}

pub fn punch_through(st: &Stance, t: f32, power: f32) -> Pose {
    let p = power.clamp(0.25, 1.0);
    let end = punch(st, 10);
    let end = punch(st, 8).mix(&end, 0.35 + 0.65 * ((p - 0.3) / 0.4).clamp(0.0, 1.0));
    // She steers the ball for as long as it flies.
    let steer = |s: f32| {
        end.with(|q| {
            q.shaft = (q.shaft + v(0.0, 0.03, 0.16 * s)).normalize();
            q.grip += v(0.0, 0.01, 0.06 * s);
            q.chest.x -= 7.0 * s;
            q.chest.z += 3.0 * s;
        })
    };
    let easy = wait(SwingStyle::Punch, 0.0).with(|q| {
        q.root_yaw = 60.0;
        q.look = v(0.5, 0.12, 0.85);
    });
    let half = eased(
        steer(0.0).mix(&easy, 0.4).with(|q| {
            q.grip = v(0.525, 1.01, 0.20);
            q.shaft = v(0.74, -0.57, 0.35);
            q.club_face = v(0.71, 0.69, 0.15);
            q.hands[0].elbow = v(-0.22, -0.06, -0.03);
        }),
        [-0.013, -0.002, 0.005, 0.08, 0.13, 0.06, 0.06, 0.25, 0.0, 0.02, 0.14, -0.52],
        [0.0; 13],
    );
    let slow = 1.2 - 0.2 * p;
    play(
        &[
            (0.0, punch(st, 7)),
            (0.075 * slow, punch(st, 7).mix(&punch(st, 8), 0.55 + 0.45 * p)),
            (0.20 * slow, end.mix(&punch(st, 8), 0.35)),
            (0.36 * slow, end),
            (1.0, end),
            (1.5, steer(1.0)),
            (2.1, steer(-0.8)),
            (2.6, steer(0.0)),
            (3.2, steer(0.0)),
            (3.6, half),
            (4.2, easy),
        ],
        t,
    )
}

/// Parts of a turn the clockwork stops at.
const TEETH: f32 = 6.0;

pub fn tick(pull: f32) -> f32 {
    ((pull.clamp(0.0, 1.0) * TEETH + 0.12).floor() / TEETH).min(1.0)
}

pub fn clock_address(st: &Stance, p: &mut Pose) {
    p.broad = BROAD;
    // Feet side by side like two books.
    let putt = st.club == Club::Putter;
    let x = if putt { 0.10 } else { (p.feet[0].at.x - 0.05).max(0.13) };
    p.feet[0] = Foot { at: v(x, 0.0, p.feet[0].at.z), yaw: if putt { 0.0 } else { 6.0 }, heel: 0.0 };
    p.feet[1] = Foot { at: v(-x, 0.0, p.feet[1].at.z), yaw: if putt { 0.0 } else { -6.0 }, heel: 0.0 };
    st.at_ball(p, st.ball.x + st.ahead());
}

pub fn clock_hit(st: &Stance) -> Pose {
    st.address().with(|p| {
        p.hips += v(0.05, st.dip - st.sink, 0.0);
        p.hip.x += 22.0;
        p.chest.z -= 5.0;
        p.feet[1].heel = 6.0;
        st.meet(p, st.ball.x + st.ahead() + 0.04, st.lift(), 0.0);
    })
}

/// The whole of him turned like a hand on a dial. `a` and `cock` in degrees, minus is back.
fn dial(st: &Stance, a: f32, cock: f32) -> Pose {
    st.address().with(|p| {
        let hub = v(p.grip.x, 1.40, 0.08);
        let axis = st.plane();
        let q = Quat::from_axis_angle(axis, a.to_radians());
        p.grip = hub + q * (p.grip - hub);
        p.shaft = Quat::from_axis_angle(axis, (a + cock).to_radians()) * p.shaft;
        p.club_face = st.face(p.shaft);
        p.taut = (a.abs() / 20.0).min(1.0) * if a > 100.0 { 0.8 } else { 1.0 };
        p.chest.x += a * 0.74;
        p.hip.x += a * if a < 0.0 { 0.22 } else { 0.62 };
        p.hips.x += if a < 0.0 { a * 0.0001 } else { (a * 0.002).min(0.13) };
        if a > 0.0 {
            p.chest.y -= a * 0.16;
            p.hip.y -= a * 0.12;
            p.feet[1].heel = (a - 40.0).max(0.0) * 0.55;
            p.feet[1].yaw += (a - 30.0).max(0.0) * 0.35;
        }
    })
}

const BACK: (f32, f32) = (-122.0, -78.0);

pub fn clock_back(st: &Stance, pull: f32) -> Pose {
    let k = tick(pull);
    dial(st, BACK.0 * k, BACK.1 * smooth((k - 0.1) / 0.8))
}

pub fn clock_down(st: &Stance, k: f32, power: f32) -> Pose {
    let top = tick(power).max(0.17);
    let (a, c) = (BACK.0 * top, BACK.1 * smooth((top - 0.1) / 0.8));
    let hit = clock_hit(st);
    let turn = k * k * (2.0 - k);
    dial(st, a * (1.0 - turn), c * (1.0 - k.powi(3))).mix(&hit, smooth((k - 0.55) / 0.45))
}

pub fn clock_through(st: &Stance, t: f32, power: f32) -> Pose {
    let p = 0.45 + 0.55 * power.clamp(0.0, 1.0);
    let at = |a: f32, c: f32, x: f32| {
        dial(st, a * p, c * p).with(|q| {
            q.look = st.see_ball().lerp(v(0.97, 0.10, 0.20), x);
            q.face = face(&[(BROWS, 0.7 * x), (SURPRISE, 0.25 * x)]);
        })
    };
    let (a, b, c) = (at(58.0, 0.0, 0.0), at(106.0, 16.0, 0.5), at(158.0, 26.0, 1.0));
    // Runs down like a spring: one breath and the shoulders drop.
    let sigh = c.with(|q| {
        q.grip -= v(0.0, 0.07, 0.0);
        q.chest.y += 7.0;
        q.hips.y -= 0.03;
        q.face = face(&[(SMILE, 0.7), (BROWS, 0.8)]);
    });
    let easy = wait(SwingStyle::Clockwork, 0.0).with(|q| {
        q.root_yaw = 60.0;
        q.look = v(0.5, 0.12, 0.85);
    });
    play(
        &[
            (0.0, clock_down(st, 1.0, power)),
            (0.08, a),
            (0.24, a),
            (0.29, b),
            (0.45, b),
            (0.50, c),
            (1.9, c),
            (2.3, sigh),
            (2.8, sigh),
            (3.7, easy),
        ],
        t,
    )
}

// Between shots.

/// Small turns that keep every joint in what a body can do. `club`: hands, shaft, face of the club, elbow.
/// `free`, the other hand: place, palm, fingers, elbow, curl.
pub(super) fn eased(p: Pose, club: [f32; 12], free: [f32; 13]) -> Pose {
    let d = |k: &[f32], i: usize| v(k[i * 3], k[i * 3 + 1], k[i * 3 + 2]);
    let way = |a: Vec3, by: Vec3| (a.normalize_or(Vec3::Z) + by).normalize_or(Vec3::Z);
    p.with(|p| {
        p.grip += d(&club, 0);
        p.shaft = way(p.shaft, d(&club, 1));
        if d(&club, 2) != Vec3::ZERO {
            p.club_face = way(p.club_face, d(&club, 2));
        }
        p.hands[0].elbow += d(&club, 3);
        let h = &mut p.hands[1];
        h.at += d(&free, 0);
        h.palm = way(h.palm, d(&free, 1));
        h.fingers = way(h.fingers, d(&free, 2));
        h.elbow += d(&free, 3);
        h.curl += free[12];
    })
}

pub fn carriage(style: SwingStyle, p: &mut Pose) {
    if style == SwingStyle::Aria {
        return style_aria::carriage(p);
    }
    if style == SwingStyle::Punch {
        // Sea legs.
        p.feet[0].at.x += 0.045;
        p.feet[1].at.x -= 0.045;
        p.feet[0].yaw += 6.0;
        p.feet[1].yaw -= 6.0;
        p.hips.y -= 0.012;
    } else {
        p.feet[0].at.x -= 0.035;
        p.feet[1].at.x += 0.035;
        p.chest.y += 5.0;
        p.look.y -= 0.03;
    }
}

/// Moves made for all, for somebody with wide hips and for somebody tall.
pub fn greets(style: SwingStyle, p: &mut Pose) {
    if style == SwingStyle::Axe {
        *p = eased(
            *p,
            [-0.003, -0.012, 0.003, 0.001, 0.093, 0.257, -0.011, 0.028, 0.001, -0.045, 0.080, 0.048],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.001, 0.004, 0.003, -0.192, -0.022, -0.189, 0.0],
        );
    }
    if !matches!(style, SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Spring) {
        return;
    }
    let h = &mut p.hands[1];
    h.elbow.x -= 0.5 * smooth((h.at.y - 1.0) / 0.3);
    match style {
        SwingStyle::Punch => {
            // A fist goes up to that of a tall friend.
            h.at += v(-0.07, 0.14, -0.06) * smooth(h.curl - 0.3);
            let low = smooth((1.22 - h.at.y) / 0.16);
            h.at.x -= 0.10 * low;
            h.at.z = h.at.z.lerp(h.at.z.max(0.12), low);
            h.elbow.x -= 0.5 * low;
        }
        SwingStyle::Clockwork => h.at.y -= 0.12 * smooth((h.at.y - 1.30) / 0.20),
        _ => {}
    }
}

pub fn wait_b(style: SwingStyle, t: f32) -> Pose {
    if style == SwingStyle::Aria {
        return style_aria::wait(t);
    }
    if style == SwingStyle::Punch {
        // The deck goes up and down under her.
        let swell = (t * 0.9).sin();
        return eased(
            hold_club().with(|p| {
                p.hips.x += 0.028 * swell;
                p.hip.z += 2.6 * swell;
                p.chest.z -= 2.0 * swell;
                p.chest.y -= 2.0;
                p.grip = v(0.33, 0.965, 0.20);
                p.shaft = v(0.30, -0.77, 0.56);
                p.club_face = v(0.88, 0.0, 0.47);
                p.hands[0].elbow = v(-0.2, 0.05, -0.1);
                p.hands[1] = Hand {
                    // A thumb in the waistcoat.
                    at: v(-0.19 + 0.022 * swell, 1.088, 0.206),
                    palm: v(0.36, 0.0, -0.93),
                    fingers: v(0.77, -0.61, 0.14),
                    curl: 0.45,
                    elbow: v(-0.95, 0.1, -0.15),
                    ..default()
                };
                p.look = v(0.30 * (t * 0.27).sin(), 0.02, 1.0);
                p.face = face(&[(SMILE, 0.35), (SMIRK, 0.25)]);
            }),
            [-0.013, -0.017, 0.002, 0.05, -0.03, 0.06, 0.13, -0.15, -0.10, 0.08, -0.08, 0.12],
            [-0.020, 0.008, 0.009, 0.08, 0.07, -0.03, -0.04, 0.02, -0.04, -0.28, 0.01, 0.13, -0.01],
        );
    }
    // As straight as a sentry of clockwork, with a head that ticks.
    let beat = (t * 1.0).rem_euclid(2.0);
    let side = if beat < 1.0 { 1.0 } else { -1.0 } * smooth(beat.fract() / 0.10).mul_add(2.0, -1.0);
    hold_club().with(|p| {
        p.hands[1].at = v(-0.225, 0.80, 0.05);
        p.tilt = 5.0 * side;
        p.chest.z = 1.0 * side;
        p.look = v(0.12 * side, 0.0, 1.0);
        p.face = face(&[(SMILE, 0.3), (BROWS, 0.5)]);
    })
}

pub fn portrait_b(style: SwingStyle) -> [f32; 11] {
    if style == SwingStyle::Aria {
        return style_aria::portrait();
    }
    if style == SwingStyle::Punch {
        face(&[(SMILE, 0.6), (SMIRK, 0.35)])
    } else {
        face(&[(SMILE, 0.55), (BROWS, 0.7), (SURPRISE, 0.1)])
    }
}

/// Her free hand on its way to the waistcoat, clear of the hip.
fn between(base: Pose) -> Pose {
    base.with(|p| p.hands[1].at += v(-0.08, 0.10, 0.14))
}

// What they do before a shot.

/// A wet finger held up into the wind.
pub fn feel_wind(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0);
    let point = |at: Vec3| Hand {
        at,
        palm: v(0.3, 0.0, -1.0),
        fingers: v(0.1, 1.0, 0.0),
        curl: 0.55,
        elbow: v(-0.5, -0.2, 0.0),
        ..default()
    };
    let lick = eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.06, 1.395, 0.25),
                fingers: v(0.35, 0.92, -0.16),
                elbow: v(-0.5, -0.2, 0.25),
                ..point(Vec3::ZERO)
            };
            p.face = face(&[(JAW, 0.2), (BROWS, 0.3)]);
            p.look = v(0.1, -0.05, 1.0);
        }),
        [0.0; 12],
        [-0.003, -0.006, 0.012, 0.0, 0.0, 0.0, 0.067, -0.028, 0.053, -0.106, -0.037, 0.068, 0.002],
    );
    let up = eased(
        base.with(|p| {
            p.hands[1] = point(v(-0.30, 1.88, 0.16));
            p.look = v(-0.30, 0.42, 0.9);
            p.chest = v(-6.0, -6.0, 3.0);
            p.face = face(&[(SMIRK, 0.4), (0, 0.7), (BROWS, 0.3)]);
        }),
        [0.0; 12],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.006],
    );
    let turn = up.with(|p| {
        p.hands[1].at.x += 0.07;
        p.tilt = 8.0;
    });
    let nod = between(base).with(|p| {
        p.look = v(0.1, -0.22, 1.0);
        p.face = face(&[(SMILE, 0.6), (SMIRK, 0.3)]);
    });
    play(
        &[
            (0.0, base),
            (0.16, between(base)),
            (0.35, lick),
            (0.55, lick),
            (0.95, up),
            (1.35, turn),
            (1.75, up),
            (2.15, nod),
            (2.5, base),
        ],
        t,
    )
}

/// Pulls the cap down. This is the weather she likes.
pub fn tug(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0);
    let hold = eased(
        base.with(|p| {
            p.hands[1] = peak_hand();
            p.look = v(0.0, 0.05, 1.0);
        }),
        [0.0; 12],
        [-0.030, -0.022, -0.007, 0.06, -0.04, -0.01, -0.04, -0.08, 0.17, -0.28, 0.0, 0.04, -0.01],
    );
    let down = hold.with(|p| {
        p.look = v(0.0, -0.30, 1.0);
        p.chest.y += 5.0;
        p.face = face(&[(SMIRK, 0.8), (SMILE, 0.3)]);
    });
    play(&[(0.0, base), (0.35, hold), (0.55, down), (0.85, down), (1.3, base)], t)
}

/// At the peak of the cap.
fn peak_hand() -> Hand {
    Hand {
        at: v(-0.09, 1.74, 0.295),
        palm: v(0.57, -0.47, -0.67),
        fingers: v(0.43, 0.90, 0.0),
        curl: 0.45,
        elbow: v(-0.8, 0.1, 0.0),
        ..default()
    }
}

/// Winds himself up with a key that only he can see.
pub fn key_up(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Clockwork, 0.5).with(|p| (p.tilt, p.look) = (0.0, v(-0.25, -0.12, 1.0)));
    let k = smooth(t / 0.35) * smooth((2.3 - t) / 0.35);
    // Three quick half turns, and back for the next.
    let u = ((t - 0.35) / 0.55).max(0.0);
    let a = (u.floor() + smooth(u.fract() / 0.55)) * PI;
    let on = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.29, 1.06 + 0.035 * a.sin(), 0.10 + 0.035 * a.cos()),
            palm: v(1.0, 0.0, 0.0),
            fingers: v(0.2, a.sin() * 0.8, 0.75 + 0.4 * a.cos()),
            curl: 0.75,
            elbow: v(-0.9, 0.2, -0.4),
            ..default()
        };
        p.hips.y += 0.004 * u.min(3.0);
        p.chest.y = 5.0 - 2.4 * u.min(3.0);
        p.chest.z = 4.0;
        p.face = face(&[(BROWS, 0.4 + 0.2 * u.min(3.0)), (SMILE, 0.4)]);
    });
    base.mix(&on, k)
}

/// Pushes his glasses up.
fn glasses(base: Pose, k: f32) -> Pose {
    let on = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.045, 1.53, 0.25),
            palm: v(0.5, 0.0, -0.85),
            fingers: v(0.35, 0.95, -0.05),
            curl: 0.6,
            elbow: v(-0.5, -0.2, 0.0),
            ..default()
        };
    });
    base.mix(&on, k)
}

pub fn before_b(style: SwingStyle, club: Club, u: f32, first: bool, lie: Surface) -> Option<Pose> {
    if club == Club::Putter {
        return None;
    }
    if style == SwingStyle::Aria {
        return (first && u < 2.6).then(|| style_aria::warm_up(u));
    }
    if style == SwingStyle::Clockwork {
        return (first && u < 2.3).then(|| key_up(u));
    }
    let trouble = matches!(lie, Surface::Rough | Surface::DeepRough | Surface::Sand | Surface::FirstCut);
    if first && u < 2.5 { Some(feel_wind(u)) } else { (trouble && u < 1.3).then(|| tug(u)) }
}

/// On a green every spring in him rattles, on top of how he stands there.
pub fn rattles(p: &mut Pose, u: f32, tense: bool) {
    let much = if tense { 1.0 } else { 0.45 };
    let shake = |f: f32| (u * f).sin() * (0.65 + 0.35 * (u * 2.3).sin()) * much;
    p.hips.x += 0.004 * shake(41.0);
    p.feet[0].heel += 5.0 * shake(37.0).max(0.0);
    p.feet[1].heel += 5.0 * shake(43.0).max(0.0);
    p.grip.x += 0.0035 * shake(33.0);
    p.face = face(&[(SAD, 0.35 * much), (BROWS, 0.9 * much), (SURPRISE, 0.2 * much)]);
    if tense {
        // Looks at the hole, at the ball, at the hole.
        let far = smooth(((u * 0.9).sin() - 0.2) * 3.0);
        p.look = p.look.lerp(v(0.85, -0.45, 0.35), far);
        *p = glasses(*p, smooth((u - 0.4) / 0.35) * smooth((1.5 - u) / 0.35));
        if u < 1.4 {
            p.hands[1].lock = 0.0;
        }
    }
}

// What they do after one.

/// When the horn sounds in a celebration.
const HORN: [f32; 2] = [0.76, 1.86];

/// A cord above her head that nobody else can see, and a very large ship.
fn horn(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0).with(|p| p.face = face(&[(LAUGH, 0.7), (BROWS, 0.4)]));
    let reach = eased(
        base.with(|p| {
            p.hands[1] = fist(v(-0.26, 2.10, 0.06), v(0.1, 1.0, 0.0));
            p.look = v(-0.12, 0.45, 1.0);
            p.chest = v(0.0, -8.0, 5.0);
            p.hips.y = 0.012;
            p.feet[0].heel = 14.0;
            p.feet[1].heel = 20.0;
            p.face = face(&[(LAUGH, 1.0), (BROWS, 0.8), (JAW, 0.3)]);
        }),
        [0.0, 0.0, 0.0, 0.30, 0.33, 0.17, 0.0, 0.0, 0.0, -0.25, 0.14, 0.16],
        [-0.001, -0.063, -0.053, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    );
    let pull = eased(
        reach.with(|p| {
            p.hands[1] = fist(v(-0.30, 1.62, 0.16), v(0.1, 1.0, 0.0));
            p.hips.y = -0.085;
            p.feet[0].heel = 0.0;
            p.feet[1].heel = 0.0;
            p.chest = v(0.0, 9.0, -3.0);
            p.look = v(0.0, 0.12, 1.0);
            // Hooooot.
            p.face = face(&[(SURPRISE, 0.7), (JAW, 0.75), (BROWS, 0.4)]);
        }),
        [0.040, 0.011, -0.035, 0.44, -0.33, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.51, -0.15, -0.13, 0.0, 0.52, -0.06, -0.21, -0.31, -0.34, 0.0],
    );
    let hum = |s: f32| pull.with(|p| p.hands[1].at.y += 0.015 * s);
    let glad = eased(
        base.with(|p| {
            p.hands[1] = Hand { at: v(-0.36, 0.98, 0.12), ..hip_hand(1) };
            p.chest.y = -6.0;
            p.look.y = 0.10;
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.35)]);
        }),
        [0.066, -0.052, 0.025, 0.0, 0.0, 0.0, -0.01, -0.14, 0.58, -0.44, 0.30, -0.44],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.13, -0.03, 0.25, 0.0, 0.0, 0.0, -0.05],
    );
    play(
        &[
            (0.0, base),
            (0.36, reach),
            (0.58, reach),
            (HORN[0], pull),
            (0.95, hum(1.0)),
            (1.20, pull),
            (1.50, reach),
            (1.68, reach),
            (HORN[1], pull),
            (2.05, hum(1.0)),
            (2.35, hum(-1.0)),
            (2.60, pull),
            (3.10, glad),
            (9.0, glad),
        ],
        t,
    )
}

/// At a wheel as wide as she is. The club is the handle of a spoke and points away from her. `a` from -1 to 1.
fn wheel(base: Pose, a: f32) -> Pose {
    const FAR: f32 = 0.95;
    let rim = |a: f32| v(0.30 * a.cos(), 1.20 + 0.30 * a.sin(), 0.42);
    let at = |a: f32| {
        base.with(|p| {
            p.grip = rim(a);
            p.shaft = v(a.cos(), a.sin(), 0.12).normalize();
            p.club_face = Vec3::Z;
            p.hands[1] = fist(rim(a + PI), v(-a.sin(), a.cos(), 0.3));
            p.chest = v(12.0 * a.sin(), 8.0, 14.0 * a.sin());
            p.hips.x = -0.09 * a.sin();
            p.look = v(-0.30 * a.sin(), 0.10, 1.0);
        })
    };
    let end = if a < 0.0 {
        eased(
            at(-FAR),
            [-0.010, -0.044, -0.016, -0.02, 0.57, 0.49, -0.32, -0.20, 0.39, -0.10, 0.33, 0.52],
            [-0.003, 0.003, 0.002, 0.08, 0.02, -0.06, -0.09, -0.04, 0.0, 0.13, 0.10, 0.07, -0.07],
        )
    } else {
        eased(
            at(FAR),
            [0.029, -0.005, -0.030, -0.32, 0.06, -0.22, -0.15, 0.62, -0.87, 0.07, -0.24, -0.64],
            [-0.043, 0.003, 0.029, -0.07, 0.33, -0.02, 0.54, 0.16, -0.19, 0.19, -0.98, 0.22, -0.04],
        )
    };
    eased(
        at(0.0),
        [-0.001, -0.037, -0.005, -0.27, 0.22, -0.13, -0.40, 0.03, 0.18, 0.29, -0.65, -0.67],
        [0.011, 0.007, 0.006, -0.23, -0.20, 0.07, 0.32, -0.18, -0.08, -0.46, 0.50, 0.17, 0.12],
    )
    .mix(&end, a.abs())
}

/// Hard to starboard, full ahead, and the cap goes round over her head.
fn helm(t: f32) -> Pose {
    const SPIN: f32 = 1.9;
    let base = hold_club().with(|p| {
        p.hips.y = -0.07;
        p.feet[0].at.x = 0.24;
        p.feet[1].at.x = -0.24;
        p.face = face(&[(LAUGH, 1.0), (JAW, 0.5), (BROWS, 0.5)]);
    });
    if t < SPIN {
        return hold_club().mix(&wheel(base, -(t * 6.6).sin()), smooth(t / 0.3));
    }
    let u = t - SPIN;
    let wave = |a: f32| {
        eased(
            base.with(|p| {
                let up = (u * 7.0).sin().max(0.0);
                p.hands[1] = fist(v(-0.24 + 0.10 * a.cos(), 1.96, 0.08 + 0.10 * a.sin()), v(-0.2, 1.0, 0.0));
                p.grip = v(0.44, 1.30, 0.16);
                p.shaft = v(0.30, 0.95, 0.0);
                p.root.y = 0.09 * up;
                p.hips.y = -0.05 + 0.05 * up;
                p.feet[0].heel = 40.0 * up;
                p.feet[1].heel = 40.0 * up;
                p.look = v(0.0, 0.30, 1.0);
                p.chest = v(0.0, -7.0, 4.0);
            }),
            [0.0; 12],
            [0.008, -0.016, 0.017, -0.02, -0.13, -0.15, 0.18, 0.46, -0.04, -0.62, 0.53, -0.17, 0.04],
        )
    };
    let grab = eased(
        base.with(|p| p.hands[1] = peak_hand()),
        [0.011, -0.017, -0.015, -0.29, 0.21, 0.0, -1.38, -0.07, 0.44, -0.17, -0.15, -0.13],
        [-0.004, 0.022, 0.013, -0.43, -0.27, -0.01, 0.02, 0.25, 0.12, 0.23, 0.25, 0.30, 0.0],
    );
    if u < 0.38 {
        return play(&[(0.0, base), (0.28, grab), (0.38, grab)], u);
    }
    grab.mix(&wave(u * 8.0), smooth((u - 0.38) / 0.25))
}

/// Two fingers to the cap.
fn touch(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0).with(|p| p.face = face(&[(SMILE, 0.9)]));
    let on = eased(
        base.with(|p| {
            p.hands[1] = Hand { curl: 0.3, ..peak_hand() };
            p.look = v(0.1, -0.12, 1.0);
            p.chest.y += 4.0;
            p.face = face(&[(SMILE, 1.0), (0, 0.9)]);
        }),
        [0.0; 12],
        [-0.003, -0.028, 0.011, 0.05, 0.02, -0.11, -0.04, -0.09, 0.09, -0.02, 0.08, 0.12, -0.04],
    );
    let off = eased(
        on.with(|p| {
            p.hands[1] =
                Hand { at: v(-0.34, 1.68, 0.42), palm: v(0.5, -0.7, 0.2), fingers: v(-0.1, 0.8, 0.6), curl: 0.25, ..default() };
            p.look = v(0.05, 0.08, 1.0);
            p.face = face(&[(SMILE, 1.0), (SMIRK, 0.3)]);
        }),
        [0.0; 12],
        [0.018, -0.007, -0.009, 0.0, 0.01, 0.0, 0.0, 0.06, -0.02, 0.01, 0.01, 0.0, 0.18],
    );
    play(&[(0.0, base), (0.40, on), (0.75, on), (1.0, off), (1.5, off), (1.9, between(base)), (2.2, base), (9.0, base)], t)
}

/// Looks out for land.
fn lookout(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0);
    let see = |x: f32| {
        eased(
            base.with(|p| {
                p.hands[1] = Hand {
                    at: v(-0.115, 1.73, 0.27),
                    palm: v(0.0, -1.0, 0.1),
                    fingers: v(0.9, 0.05, 0.35),
                    curl: 0.08,
                    elbow: v(-0.7, 0.5, 0.0),
                    ..default()
                };
                p.look = v(x, 0.06, 1.0);
                p.chest.x = x * 26.0;
                p.face = face(&[(SMIRK, 0.4), (0, 0.35), (1, 0.35)]);
            }),
            [0.0; 12],
            [0.0, 0.0, 0.002, 0.0, 0.01, 0.0, 0.0, 0.0, -0.01, -0.01, -0.01, -0.01, 0.06],
        )
    };
    play(
        &[
            (0.0, base),
            (0.45, see(-0.45)),
            (0.9, see(-0.45)),
            (1.7, see(0.5)),
            (2.2, see(0.5)),
            (2.6, between(base)),
            (2.9, base),
            (9.0, base),
        ],
        t,
    )
}

/// She has words with the sky.
fn scold(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Punch, 0.0).with(|p| p.face = face(&[(FROWN, 0.6), (SMIRK, 0.3)]));
    let up = |x: f32| {
        eased(
            base.with(|p| {
                p.hands[1] = Hand {
                    at: v(-0.30 + x, 1.62, 0.36),
                    palm: v(0.9, 0.0, 0.2),
                    fingers: v(x * 3.0, 1.0, 0.25),
                    curl: 0.7,
                    ..default()
                };
                p.look = v(-0.15, 0.55, 0.9);
                p.chest = v(-5.0, -6.0, 0.0);
                p.face = face(&[(ANGRY, 0.55), (JAW, 0.3), (SMIRK, 0.4)]);
            }),
            [0.0; 12],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0],
        )
    };
    let hips = eased(
        base.with(|p| {
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.13, -0.01, 0.0);
            p.tilt = 7.0;
            p.look = v(0.15, -0.05, 1.0);
            p.face = face(&[(SMIRK, 0.8), (BROWS, 0.6)]);
        }),
        [0.0; 12],
        [-0.005, -0.005, 0.003, 0.02, 0.0, 0.01, -0.01, 0.03, 0.0, -0.01, 0.02, 0.0, 0.0],
    );
    play(
        &[
            (0.0, base),
            (0.4, up(0.0)),
            (0.6, up(0.06)),
            (0.8, up(-0.06)),
            (1.0, up(0.06)),
            (1.2, up(-0.06)),
            (1.7, hips),
            (9.0, hips),
        ],
        t,
    )
}

/// Lost at sea: the cap comes off, under the arm it goes, and a salute.
const CAP: [f32; 5] = [0.50, 1.15, 2.70, 3.25, 3.5];

fn salute(t: f32) -> Pose {
    let base = eased(
        hold_club().with(|p| {
            p.chest.y = 0.0;
            p.grip = v(0.335, 0.94, 0.18);
            p.shaft = v(0.065, -0.95, 0.30);
            p.hands[0].elbow = v(0.2, 0.08, -0.05);
            p.face = face(&[(SAD, 0.7), (FROWN, 0.3)]);
            p.look = v(0.05, -0.05, 1.0);
        }),
        [-0.012, -0.070, -0.011, -0.16, 0.11, -0.01, 0.0, 0.0, 0.0, 0.32, -0.29, 0.37],
        [-0.065, -0.011, 0.027, 0.21, -0.06, -0.34, 0.29, 0.17, -0.30, 0.0, -0.14, -0.12, -0.01],
    );
    let grab = eased(
        base.with(|p| p.hands[1] = peak_hand()),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.23, -0.25, -0.45, 0.11, -0.51, -0.38],
        [0.0; 13],
    );
    let lift = grab.with(|p| p.hands[1].at += v(0.0, 0.14, 0.10));
    // Left elbow out a little: room for a cap.
    let stow = eased(
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(0.14, 1.166, 0.286),
                palm: v(0.63, 0.07, -0.78),
                fingers: v(0.97, 0.0, -0.24),
                curl: 0.43,
                elbow: v(-0.33, -0.07, 0.65),
                ..default()
            };
            p.club_face = v(0.88, -0.29, -0.36);
            p.hands[0].elbow = v(0.31, 0.48, 0.0);
            p.look = v(0.15, -0.35, 1.0);
        }),
        [0.0; 12],
        [-0.022, -0.038, 0.016, -0.60, 0.34, 0.69, -0.13, -0.43, -0.07, -0.43, 0.12, 0.44, -0.14],
    );
    let still = eased(
        base.with(|p| {
            p.hands[0].elbow = v(0.6, 0.2, -0.05);
            p.hands[1] = Hand {
                at: v(-0.155, 1.695, 0.15),
                palm: v(0.25, -0.75, 0.35),
                fingers: v(0.75, 0.62, 0.05),
                curl: 0.02,
                elbow: v(-1.1, 0.7, 0.0),
                ..default()
            };
            p.chest = v(0.0, -7.0, 0.0);
            p.hips.y = 0.004;
            p.feet[0] = Foot { at: v(0.045, 0.0, 0.10), yaw: 14.0, heel: 0.0 };
            p.feet[1] = Foot { at: v(-0.045, 0.0, 0.10), yaw: -14.0, heel: 0.0 };
            p.look = v(0.0, 0.10, 1.0);
            p.face = face(&[(SAD, 0.9), (BROWS, 0.4)]);
        }),
        [0.022, 0.023, -0.023, 0.03, -0.05, 0.11, -0.33, 1.06, -0.49, -0.01, 0.16, 0.08],
        [0.036, -0.019, 0.057, -0.22, 0.04, 0.18, -0.04, 0.48, -0.29, 0.0, 0.0, 0.0, 0.0],
    );
    let shut = still.with(|p| {
        (p.face[0], p.face[1]) = (0.9, 0.9);
        p.look.y = -0.12;
    });
    play(
        &[
            (0.0, base),
            (0.40, grab),
            (CAP[0], grab),
            (0.72, lift),
            (1.05, stow),
            (CAP[1], stow),
            (1.50, still),
            (1.95, still),
            (2.05, shut),
            (2.30, shut),
            (2.60, stow),
            (CAP[2], stow),
            (3.02, lift),
            (CAP[3], grab),
            (CAP[4], grab),
            (3.9, base),
            (9.0, base),
        ],
        t,
    )
}

/// One very small pump of the fist, a look left and right, and then the other one.
fn pumps(t: f32) -> Pose {
    let base = eased(
        wait_b(SwingStyle::Clockwork, 0.5).with(|p| {
            p.tilt = 0.0;
            p.hands[1] = fist(v(-0.13, 1.14, 0.22), v(0.2, 0.9, 0.3));
            p.face = face(&[(SMILE, 0.6), (BROWS, 0.6)]);
            p.look = v(0.0, -0.04, 1.0);
        }),
        [0.012, -0.001, -0.002, -0.14, -0.01, 0.02, -0.06, 0.15, 0.02, -0.29, -0.18, -0.06],
        [0.017, -0.004, 0.004, -0.03, 0.02, -0.04, -0.11, 0.0, -0.22, -0.27, 0.28, 0.10, 0.01],
    );
    let small = base.with(|p| {
        p.hands[1].at += v(0.0, -0.085, 0.015);
        p.face = face(&[(SMILE, 0.9), (0, 0.7), (1, 0.7)]);
        p.chest.y += 3.0;
    });
    let side = |x: f32| {
        base.with(|p| {
            p.look = v(x, 0.0, 0.8);
            p.face = face(&[(BROWS, 1.0), (SMILE, 0.3)]);
        })
    };
    let crouch = eased(
        base.with(|p| {
            p.hips.y = -0.30;
            p.chest.y = 34.0;
            p.hands[1] = fist(v(-0.26, 0.74, 0.20), v(0.0, 0.5, 0.8));
            p.grip = v(0.366, 1.07, 0.215);
            p.shaft = v(0.65, 0.76, 0.08);
            p.hands[0].elbow = v(-0.19, -0.07, 0.03);
            p.look = v(0.0, -0.1, 1.0);
            p.face = face(&[(LAUGH, 0.6), (ANGRY, 0.4)]);
        }),
        [0.006, -0.007, -0.006, -0.04, 0.04, 0.01, -0.13, 0.08, -0.12, -0.04, -0.07, 0.01],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.01, 0.01, 0.04, 0.0],
    );
    let air = eased(
        base.with(|p| {
            p.root.y = 0.32;
            p.chest = v(0.0, -14.0, 0.0);
            p.hands[1] = fist(v(-0.22, 2.02, 0.10), v(0.0, 1.0, 0.0));
            p.grip = v(0.38, 1.55, 0.10);
            p.shaft = v(0.45, 0.89, 0.0);
            p.feet[0] = Foot { at: v(0.24, 0.06, 0.26), yaw: 14.0, heel: 50.0 };
            p.feet[1] = Foot { at: v(-0.22, 0.24, -0.34), yaw: -10.0, heel: 74.0 };
            p.look = v(0.0, 0.5, 1.0);
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.9), (BROWS, 0.8)]);
        }),
        [0.0, -0.004, 0.002, -0.02, -0.01, -0.01, 0.03, 0.17, -0.05, -0.02, 0.04, -0.05],
        [0.003, 0.0, 0.002, 0.0, 0.01, -0.01, 0.0, 0.02, -0.01, -0.10, 0.11, 0.01, 0.0],
    );
    let land = eased(
        crouch.with(|p| {
            p.hips.y = -0.22;
            p.chest.y = 18.0;
            p.grip = v(0.365, 0.965, 0.245);
            p.shaft = v(0.64, 0.765, -0.03);
            p.hands[1] = fist(v(-0.34, 1.0, 0.34), v(0.0, 0.8, 0.5));
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.8)]);
            p.feet[0].at.x = 0.25;
            p.feet[1].at.x = -0.25;
        }),
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.04, -0.01, 0.01, 0.03, 0.02, 0.01],
        [0.010, 0.0, 0.002, -0.01, -0.04, -0.01, -0.02, 0.07, -0.11, -0.16, 0.09, 0.02, 0.01],
    );
    let ahem = eased(
        base.with(|p| {
            p.look = v(0.15, -0.10, 1.0);
            p.face = face(&[(SMILE, 1.0), (BROWS, 0.5)]);
        }),
        [-0.001, 0.002, -0.002, 0.0, -0.01, 0.0, -0.05, 0.01, 0.04, -0.05, 0.06, 0.04],
        [0.024, -0.007, 0.003, -0.04, 0.04, -0.02, -0.04, -0.02, -0.18, -0.11, 0.15, 0.03, -0.03],
    );
    play(
        &[
            (0.0, base),
            (0.30, base),
            (0.40, small),
            (0.52, base),
            (0.62, small),
            (0.80, small),
            (1.0, side(-0.6)),
            (1.2, side(-0.6)),
            (1.35, side(0.6)),
            (1.55, side(0.6)),
            (1.85, crouch),
            (2.10, air),
            (2.32, land),
            (2.50, crouch),
            (2.74, air),
            (2.96, land),
            (3.4, glasses(ahem, 1.0)),
            (3.8, glasses(ahem, 1.0)),
            (4.2, ahem),
            (9.0, ahem),
        ],
        t,
    )
}

/// Both arms are the hands of a clock. At twelve the alarm goes off.
const NOON: f32 = 1.75;

fn alarm(t: f32) -> Pose {
    let base = eased(
        hold_club().with(|p| {
            p.feet[0].at.x = 0.09;
            p.feet[1].at.x = -0.09;
            p.look = v(0.0, 0.05, 1.0);
            p.face = face(&[(SURPRISE, 0.4), (BROWS, 0.8), (SMILE, 0.4)]);
        }),
        [-0.005, -0.039, -0.021, 0.23, 0.13, 0.20, -0.37, 0.26, 0.25, 0.78, -0.66, 0.49],
        [0.009, 0.009, -0.015, 0.05, -0.07, 0.05, 0.09, 0.08, -0.06, -0.01, -0.42, 0.07, 0.0],
    );
    // Hours, straight up is twelve.
    let hands = |l: f32, r: f32| {
        base.with(|p| {
            let at = |h: f32| {
                let a = h / 12.0 * TAU;
                v(-a.sin(), a.cos(), 0.12)
            };
            let (l, r) = (at(l), at(r));
            p.grip = v(0.17, 1.42, 0.06) + l * 0.60;
            p.shaft = (l + v(0.0, 0.0, 0.05)).normalize();
            p.club_face = Vec3::Z;
            p.hands[1] =
                Hand { at: v(-0.17, 1.42, 0.06) + r * 0.62, palm: v(0.0, 0.0, 1.0), fingers: r, curl: 0.05, ..default() };
        })
    };
    const STEPS: [([f32; 12], [f32; 13]); 5] = [
        (
            [0.002, -0.007, -0.006, -0.09, 0.17, 0.04, -0.09, -0.02, 0.04, -0.01, 0.23, 0.01],
            [0.003, -0.002, 0.007, -0.02, 0.02, 0.03, 0.01, 0.02, -0.02, 0.01, 0.01, 0.05, 0.02],
        ),
        ([0.0; 12], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.03, 0.12, 0.0]),
        ([-0.003, -0.008, 0.003, 0.02, -0.07, 0.01, -0.04, 0.03, -0.06, 0.06, 0.05, 0.09], [0.0; 13]),
        (
            [0.002, -0.003, -0.001, 0.02, 0.09, -0.02, 0.15, -0.15, 0.26, 0.10, 0.01, -0.09],
            [-0.003, -0.006, 0.001, 0.03, -0.06, 0.05, 0.09, -0.02, -0.04, -0.40, -0.11, -0.33, -0.01],
        ),
        (
            [0.003, -0.020, 0.015, 0.0, 0.0, 0.0, -0.01, -0.13, -0.06, -0.10, -0.18, 0.16],
            [0.040, -0.017, 0.027, 0.0, 0.0, -0.05, 0.04, 0.01, -0.28, -0.88, 0.13, -0.17, 0.08],
        ),
    ];
    let step = |i: usize| {
        let (club, free) = STEPS[i];
        eased(hands(9.0 + i as f32 * 0.75, 3.0 - i as f32 * 0.75), club, free)
    };
    let mut keys = vec![(0.0, base), (0.30, step(0))];
    for i in 1..5 {
        let at = 0.30 + 0.34 * i as f32;
        keys.extend([(at, step(i - 1)), (at + 0.07, step(i))]);
    }
    if t < NOON + 0.05 {
        return play(&keys, t);
    }
    let ring = (t - NOON) * 62.0;
    let loud = 1.0 - smooth((t - NOON - 1.1) / 0.1);
    let hop = ((t - NOON) * 9.0).sin().abs();
    if loud > 0.0 {
        return step(4).with(|p| {
            // Rattles off the table.
            p.chest.z += 7.0 * ring.sin() * loud;
            p.tilt = 12.0 * ring.cos() * loud;
            p.root.y = 0.05 * hop;
            p.root.x = 0.03 * ring.sin();
            p.feet[0].heel = 30.0 * hop;
            p.feet[1].heel = 30.0 * hop;
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.8), (BROWS, 1.0)]);
        });
    }
    // What is left is only joy.
    pumps(1.72 + (t - NOON - 1.2) * 0.95)
}

/// Glasses up, one nod, a thumb that would rather not be seen.
fn thumb(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Clockwork, 0.5).with(|p| {
        p.tilt = 0.0;
        p.hands[1] = Hand { at: v(-0.25, 0.86, 0.12), ..stand().hands[1] };
        p.face = face(&[(SMILE, 0.8), (BROWS, 0.4)]);
    });
    let up = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.17, 1.08, 0.32), palm: v(1.0, 0.0, 0.0), fingers: v(0.1, 0.15, 1.0), curl: 0.95, ..default() };
        p.look = v(0.1, -0.12, 1.0);
        p.face = face(&[(SMILE, 1.0), (BROWS, 0.7)]);
        p.tilt = 5.0;
    });
    play(
        &[
            (0.0, base),
            (0.35, glasses(base, 1.0)),
            (0.6, glasses(base, 1.0)),
            (1.0, up),
            (1.15, up.with(|p| p.hands[1].at.y += 0.03)),
            (1.3, up),
            (1.9, up),
            (2.5, base),
            (9.0, base),
        ],
        t,
    )
}

/// The watch lies in the free hand.
fn with_watch() -> Pose {
    wait_b(SwingStyle::Clockwork, 0.5).with(|p| {
        p.tilt = 0.0;
        p.hands[1] = Hand {
            at: v(-0.07, 1.19, 0.31),
            palm: v(0.35, 0.55, -0.75),
            fingers: v(0.92, 0.30, 0.0),
            curl: 0.42,
            elbow: v(-0.4, -0.2, 0.0),
            ..default()
        };
        p.look = v(-0.05, -0.52, 0.85);
        p.chest = v(0.0, 10.0, 0.0);
    })
}

/// A hand in the pocket of the cardigan.
fn pocket(to: &Pose) -> Pose {
    to.with(|p| {
        p.hands[1] = Hand { at: v(-0.17, 0.99, 0.16), fingers: v(0.35, -0.9, 0.0), palm: v(0.6, 0.0, -0.8), ..p.hands[1] };
        p.look = v(-0.15, -0.35, 1.0);
    })
}

/// When the watch is in his hand.
const WATCH: (f32, f32) = (0.36, 2.40);
const REWIND: (f32, f32) = (0.36, 3.65);
/// He starts to wind.
const WOUND: f32 = 0.95;

fn time_check(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Clockwork, 0.5).with(|p| p.tilt = 0.0);
    let see = with_watch().with(|p| p.face = face(&[(BROWS, 0.6), (SMILE, 0.2)]));
    let good = see.with(|p| {
        p.look = v(-0.05, -0.30, 1.0);
        p.face = face(&[(SMILE, 0.8), (BROWS, 0.8)]);
    });
    play(
        &[
            (0.0, base),
            (0.35, pocket(&see)),
            (0.75, see),
            (1.35, see),
            (1.55, good),
            (1.70, see),
            (1.95, good),
            (2.40, pocket(&good)),
            (2.9, base),
            (9.0, base),
        ],
        t,
    )
}

/// If the hands go back, so does the ball. It has never worked yet.
fn rewind(t: f32) -> Pose {
    let base = eased(
        with_watch().with(|p| {
            p.hands[1] = stand().hands[1];
            p.look = v(0.25, 0.0, 1.0);
            p.face = face(&[(SAD, 0.6), (SURPRISE, 0.4)]);
        }),
        [0.008, -0.005, -0.002, -0.11, 0.0, 0.04, 0.02, -0.10, 0.03, -0.31, -0.09, -0.25],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.03, 0.01, -0.02, -0.02, 0.05, 0.01, 0.0],
    );
    // The hand with the club turns the crown, and the club swings above it like the arm of a metronome.
    let wind = |a: f32| {
        eased(
            with_watch().with(|p| {
                p.grip = v(0.055 + 0.010 * a.cos(), 1.16 + 0.010 * a.sin(), 0.37);
                p.shaft = v(0.62 + 0.24 * (a * 0.32).sin(), 0.76, 0.05).normalize();
                p.chest.z = 2.0 * (a * 0.32).sin();
                p.face = face(&[(ANGRY, 0.35), (FROWN, 0.6), (BROWS, 0.3)]);
            }),
            [0.003, 0.004, -0.008, -0.03, 0.01, 0.10, -0.07, -0.01, -0.05, 0.07, 0.0, -0.02],
            [-0.002, 0.002, -0.001, -0.02, 0.02, -0.01, 0.0, 0.02, 0.01, -0.01, -0.01, -0.04, -0.01],
        )
    };
    if t < WOUND {
        return play(&[(0.0, base), (0.36, pocket(&base)), (0.66, with_watch()), (WOUND, wind(0.0))], t);
    }
    if t < WOUND + 1.35 {
        return wind((t - WOUND) * 24.0);
    }
    // Did it work?
    let last = wind(1.35 * 24.0);
    let hope = last.with(|p| {
        p.look = v(0.35, 0.16, 0.95);
        p.chest = v(8.0, -2.0, 0.0);
        p.face = face(&[(BROWS, 1.0), (SMILE, 0.5), (SURPRISE, 0.3)]);
    });
    let no = with_watch().with(|p| {
        p.look = v(-0.05, -0.45, 0.9);
        p.chest = v(0.0, 20.0, 0.0);
        p.hips.y = -0.05;
        p.face = face(&[(SAD, 1.0), (FROWN, 0.5)]);
    });
    let done = base.with(|p| {
        p.chest.y = 14.0;
        p.look = v(0.0, -0.3, 1.0);
        p.face = face(&[(SAD, 0.8), (FROWN, 0.3)]);
    });
    play(&[(0.0, last), (0.25, hope), (0.80, hope), (1.05, no), (1.30, pocket(&no)), (1.85, done), (9.0, done)], t - WOUND - 1.35)
}

/// Works out on his fingers what went wrong.
fn sums(t: f32) -> Pose {
    let base = wait_b(SwingStyle::Clockwork, 0.5).with(|p| {
        p.tilt = 0.0;
        p.hands[1] = Hand { at: v(-0.25, 0.86, 0.12), ..stand().hands[1] };
        p.face = face(&[(FROWN, 0.5), (BROWS, 0.4)]);
    });
    let count = |k: f32, x: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.17, 1.24 + 0.02 * k, 0.33),
                palm: v(0.2, 0.1, -1.0),
                fingers: v(0.2, 1.0, 0.1),
                curl: 0.85 - 0.25 * k,
                ..default()
            };
            p.look = v(-0.10, -0.32, 1.0);
            p.tilt = 5.0 * x;
            p.face = face(&[(FROWN, 0.5), (JAW, 0.15 + 0.1 * x), (BROWS, 0.3)]);
        })
    };
    let chin = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.05, 1.43, 0.22),
            palm: v(0.3, 0.5, -0.8),
            fingers: v(0.6, 0.75, 0.0),
            curl: 0.6,
            elbow: v(-0.3, -0.5, 0.0),
            ..default()
        };
        p.look = v(0.45, 0.25, 0.85);
        p.tilt = -9.0;
        p.face = face(&[(FROWN, 0.6), (SMIRK, 0.3), (BROWS, 0.6)]);
    });
    play(
        &[
            (0.0, base),
            (0.4, count(0.0, 0.0)),
            (0.6, count(1.0, 1.0)),
            (0.8, count(1.6, -1.0)),
            (1.0, count(2.3, 1.0)),
            (1.2, count(3.0, -1.0)),
            (1.6, chin),
            (2.6, chin),
            (3.2, base),
            (9.0, base),
        ],
        t,
    )
}

pub fn feel_b(style: SwingStyle, f: Feeling, t: f32) -> Pose {
    if style == SwingStyle::Aria {
        return style_aria::feel(f, t);
    }
    match (style, f) {
        (SwingStyle::Punch, Feeling::Record) => helm(t),
        (SwingStyle::Punch, Feeling::Thrilled) => horn(t),
        (SwingStyle::Punch, Feeling::Pleased) => touch(t),
        (SwingStyle::Punch, Feeling::Calm) => lookout(t),
        (SwingStyle::Punch, Feeling::Cross) => scold(t),
        (SwingStyle::Punch, Feeling::Furious) => salute(t),
        (_, Feeling::Record) => alarm(t),
        (_, Feeling::Thrilled) => pumps(t),
        (_, Feeling::Pleased) => thumb(t),
        (_, Feeling::Calm) => time_check(t),
        (_, Feeling::Cross) => sums(t),
        (_, Feeling::Furious) => rewind(t),
    }
}

/// How long the camera stays with them.
pub fn stay_b(style: SwingStyle, f: Feeling) -> f32 {
    match (style, f) {
        (SwingStyle::Aria, Feeling::Thrilled | Feeling::Furious) => 5.0,
        (SwingStyle::Punch, Feeling::Furious) => 4.6,
        (SwingStyle::Clockwork, Feeling::Thrilled | Feeling::Furious) => 5.0,
        (SwingStyle::Punch, Feeling::Thrilled) => 3.8,
        (_, Feeling::Pleased | Feeling::Cross) => 3.0,
        _ => 0.0,
    }
}

/// How long the way in takes.
pub const ENTER: f32 = 2.4;

/// She comes alongside at the wheel, bumps the quay and touches her cap.
pub fn dock(t: f32) -> Pose {
    const QUAY: f32 = 0.95;
    let base = hold_club().with(|p| {
        p.hips.y = -0.07;
        p.feet[0].at.x = 0.24;
        p.feet[1].at.x = -0.24;
        p.face = face(&[(SMILE, 0.9), (SMIRK, 0.4), (BROWS, 0.3)]);
    });
    let far = 1.0 - smooth(t / QUAY);
    let after = (t - QUAY).max(0.0);
    let bump = (after * 13.0).sin() * (-after * 4.5).exp();
    let turn = (0.9 + t.min(QUAY + 0.15) * 7.7).cos();
    let steer = wheel(base, if turn > 0.0 { turn * 0.85 } else { turn });
    steer.mix(&touch(after), smooth((t - QUAY - 0.08) / 0.42)).with(|p| {
        p.root.x -= 0.95 * far;
        p.root.x += 0.05 * bump;
        p.chest.z += 9.0 * far * (t * 5.0).cos() - 9.0 * bump;
        p.hip.z += 4.0 * bump;
        p.hips.y -= 0.03 * bump.abs();
    })
}

/// He comes out like the man on a tower clock: four ticks, a quarter turn, two cuckoos.
pub fn strike(t: f32) -> Pose {
    const TICK: f32 = 0.24;
    const FRONT: f32 = TICK * 4.0;
    let base = eased(
        wait_b(SwingStyle::Clockwork, 0.5).with(|p| {
            p.tilt = 0.0;
            p.face = face(&[(BROWS, 0.7), (SMILE, 0.3)]);
        }),
        [0.0; 12],
        [-0.004, 0.0, 0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    );
    if t < FRONT {
        let n = (t / TICK).floor();
        let k = smooth((t / TICK).fract() / 0.62);
        let way = (n + k) / 4.0;
        let leg = if n % 2.0 == 0.0 { k } else { 1.0 - k } * 2.0 - 1.0;
        let up = (k * PI).sin();
        let last = if n > 2.5 { k } else { 0.0 };
        let leg = leg * (1.0 - last);
        return base.with(|p| {
            p.root = v(-0.95 * (1.0 - way), 0.012 * up, 0.0);
            p.root_yaw = 90.0 * (1.0 - last);
            for (s, a) in [(0, leg), (1, -leg)] {
                p.feet[s].at.z += 0.17 * a;
                p.feet[s].at.y = if (s == 0) == (n % 2.0 == 0.0) { 0.07 * up } else { 0.0 };
                p.feet[s].heel = (-a).max(0.0) * 22.0;
            }
            p.hands[1].at += v(-0.05 * leg.abs(), 0.05 * leg.abs(), 0.26 * leg);
            p.look = v(0.0, 0.02, 1.0);
        });
    }
    let bow = base.with(|p| {
        p.hip.y = 30.0;
        p.chest.y = 30.0;
        p.hips.z = -0.14;
        p.grip = v(0.355, 0.83, 0.50);
        p.shaft = v(0.22, 0.90, 0.36);
        p.hands[0].elbow = v(0.04, 0.03, 0.08);
        p.hands[1].at = v(-0.34, 0.92, -0.16);
        p.look = v(0.0, 0.10, 1.0);
        p.face = face(&[(JAW, 0.9), (BROWS, 1.0), (SURPRISE, 0.4)]);
    });
    let shy = base.with(|p| {
        p.look = v(0.05, -0.05, 1.0);
        p.face = face(&[(SMILE, 0.9), (BROWS, 0.6)]);
    });
    play(&[(0.0, base), (0.22, bow), (0.36, bow), (0.58, base), (0.80, bow), (0.94, bow), (1.20, shy), (1.6, shy)], t - FRONT)
}

/// On show in the menus after the way in: the pose, and the mood it is borrowed from.
pub fn idle_b(style: SwingStyle, t: f32) -> (Pose, Option<(Feeling, f32)>) {
    let punch = style == SwingStyle::Punch;
    let u = t.rem_euclid(if punch { 16.0 } else { 12.0 });
    let mood = |f: Feeling, s: f32| (feel_b(style, f, s), Some((f, s)));
    let indoors = |(p, m)| (super::style_aria::indoors(p), m);
    match u {
        u if style == SwingStyle::Aria => match u {
            u if (1.0..3.7).contains(&u) => indoors(mood(Feeling::Calm, u - 1.0)),
            u if (4.6..7.4).contains(&u) => indoors(mood(Feeling::Pleased, u - 4.6)),
            u if (8.2..11.6).contains(&u) => indoors(mood(Feeling::Thrilled, u - 8.2)),
            _ => indoors((wait_b(style, t), None)),
        },
        u if punch && (1.0..3.5).contains(&u) => (feel_wind(u - 1.0), None),
        u if punch && (5.0..8.0).contains(&u) => mood(Feeling::Calm, u - 5.0),
        u if punch && (9.0..11.6).contains(&u) => mood(Feeling::Pleased, u - 9.0),
        u if punch && (12.4..15.4).contains(&u) => mood(Feeling::Thrilled, u - 12.4),
        u if !punch && (1.2..4.2).contains(&u) => mood(Feeling::Calm, u - 1.2),
        u if !punch && (5.0..7.3).contains(&u) => (key_up(u - 5.0), None),
        u if !punch && (8.4..11.0).contains(&u) => mood(Feeling::Pleased, u - 8.4),
        _ => (wait_b(style, t), None),
    }
}

/// The mood on show `t` seconds after they came, for what they hold.
pub fn mood_b(style: SwingStyle, t: f32, quiet: bool) -> Option<(Feeling, f32)> {
    let t = if quiet { t } else { t - ENTER };
    if t < 0.0 { None } else { idle_b(style, t).1 }
}

// Things they hold.

/// Shapes made once.
#[derive(Resource, Default)]
pub struct Own {
    watch: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)>,
    stool: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)>,
}

/// Where a cap that is not on a head is held, and from when.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cap {
    #[default]
    Head,
    Hand(Affine3A),
    Arm(Affine3A),
}

/// What an actor carries of all this.
#[derive(Default)]
pub struct Carried {
    pub mood: Option<(Feeling, f32)>,
    cap: Cap,
    watch: Option<Entity>,
    stool: Option<Entity>,
}

fn make(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut paint = |c: u32, rough: f32, metal: f32| {
        mats.add(StandardMaterial {
            base_color: crate::ui::kit::hue(c),
            perceptual_roughness: rough,
            metallic: metal,
            ..default()
        })
    };
    let (gold, white, ink) = (paint(0xE2B04E, 0.28, 0.85), paint(0xFBF6E8, 0.35, 0.0), paint(0x2A2230, 0.5, 0.0));
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    let mut w = vec![
        (meshes.add(Cylinder::new(0.034, 0.012)), gold.clone(), Transform::from_rotation(flat)),
        (
            meshes.add(Torus { minor_radius: 0.004, major_radius: 0.032 }),
            gold.clone(),
            Transform::from_xyz(0.0, 0.0, 0.006).with_rotation(flat),
        ),
        (meshes.add(Cylinder::new(0.0285, 0.002)), white, Transform::from_xyz(0.0, 0.0, 0.0065).with_rotation(flat)),
        (meshes.add(Cylinder::new(0.006, 0.012)), gold.clone(), Transform::from_xyz(0.0, 0.040, 0.0)),
        (
            meshes.add(Torus { minor_radius: 0.0016, major_radius: 0.009 }),
            gold,
            Transform::from_xyz(0.0, 0.053, 0.0).with_rotation(flat),
        ),
    ];
    for (long, wide, a) in [(0.021, 0.0030, 0.3f32), (0.015, 0.0042, -1.4)] {
        let q = Quat::from_rotation_z(a);
        let at = q * Vec3::Y * long * 0.42 + Vec3::Z * 0.0082;
        w.push((meshes.add(Cuboid::new(wide, long, 0.001)), ink.clone(), Transform::from_translation(at).with_rotation(q)));
    }
    let stool = style_f::stool(&mut meshes, &mut mats);
    commands.insert_resource(Own { watch: w, stool });
}

/// Moves the cap and the watch with the hands. `base` is the whole person.
pub fn carry(
    commands: &mut Commands,
    root: Entity,
    own: &Own,
    c: &mut Carried,
    style: SwingStyle,
    skel: &Skeleton,
    s: &mut Solved,
    base: Transform,
    left: bool,
    parts: &mut Query<&mut Transform, (Without<super::Actor>, Without<crate::camera::Eye>)>,
) {
    if style == SwingStyle::Punch {
        pose_hat(c.mood, skel, s, left, c);
        return;
    }
    if style == SwingStyle::Still {
        let up = c.mood.map_or(0.0, |(f, t)| style_f::stool_up(f, t));
        if c.stool.is_none() && up > 0.0 {
            let e = commands.spawn((Transform::from_xyz(0.0, -9.0, 0.0), Visibility::default(), ChildOf(root))).id();
            commands.entity(e).with_children(|p| {
                for (m, k, t) in &own.stool {
                    p.spawn((Mesh3d(m.clone()), MeshMaterial3d(k.clone()), *t));
                }
            });
            c.stool = Some(e);
        }
        if let Some(mut w) = c.stool.and_then(|e| parts.get_mut(e).ok()) {
            *w = if up > 0.01 {
                base * Transform::from_scale(Vec3::new(1.0, up, up) * skel.fit)
            } else {
                Transform::from_xyz(0.0, -9.0, 0.0)
            };
        }
        return;
    }
    if style != SwingStyle::Clockwork {
        return;
    }
    let hand = usize::from(!left);
    let shown = match c.mood {
        Some((Feeling::Calm, t)) => (WATCH.0..WATCH.1).contains(&t),
        Some((Feeling::Furious, t)) => (REWIND.0..REWIND.1).contains(&t),
        _ => false,
    };
    if c.watch.is_none() {
        let e = commands.spawn((Transform::from_xyz(0.0, -9.0, 0.0), Visibility::default(), ChildOf(root))).id();
        commands.entity(e).with_children(|p| {
            for (m, k, t) in &own.watch {
                p.spawn((Mesh3d(m.clone()), MeshMaterial3d(k.clone()), *t));
            }
        });
        c.watch = Some(e);
    }
    let Some(mut w) = c.watch.and_then(|e| parts.get_mut(e).ok()) else { return };
    let (f, n, long) = skel.palm_rest(hand);
    let hand = s.palms[hand];
    let (up, out) = (hand.transform_vector3(f), hand.transform_vector3(n));
    // The dial looks out of the palm, the crown towards the other hand.
    let p = hand.transform_point3(f * long * 1.05 + n * 0.030);
    let q = Quat::from_mat3(&Mat3::from_cols(up.cross(out).normalize_or(Vec3::X), up, out));
    *w = if shown {
        base * Transform { translation: p, rotation: q, scale: Vec3::splat(1.65) }
    } else {
        Transform::from_xyz(0.0, -9.0, 0.0)
    };
}

/// Takes the cap off the head and puts it where the hand goes.
pub fn pose_hat(mood: Option<(Feeling, f32)>, skel: &Skeleton, s: &mut Solved, left: bool, c: &mut Carried) {
    let trail = usize::from(!left);
    let Some(head) = skel.hat(s) else { return };
    let hand = s.palms[trail];
    let (off, held) = match mood {
        Some((Feeling::Furious, t)) if (CAP[0]..CAP[4]).contains(&t) => (true, !(CAP[1]..CAP[2]).contains(&t)),
        Some((Feeling::Record, t)) if t >= 2.30 => (true, true),
        _ => (false, false),
    };
    let chest = skel.chest(s);
    // The cap keeps its place in whatever has just taken it.
    let now = match c.cap {
        Cap::Head => head,
        Cap::Hand(o) => hand * o,
        Cap::Arm(o) => chest * o,
    };
    c.cap = match (off, held) {
        (false, _) => Cap::Head,
        (_, true) if !matches!(c.cap, Cap::Hand(_)) => Cap::Hand(hand.inverse() * now),
        (_, false) if !matches!(c.cap, Cap::Arm(_)) => Cap::Arm(chest.inverse() * now),
        _ => c.cap,
    };
    // Slides on until the fingers have the peak.
    if let (Cap::Hand(o), Some(peak)) = (&mut c.cap, skel.peak()) {
        let (f, n, long) = skel.palm_rest(trail);
        let hold = f * long * 0.95 + n * 0.022;
        let miss = hold - o.transform_point3(peak);
        o.translation += bevy::math::Vec3A::from(miss * 0.12);
    }
    if c.cap != Cap::Head {
        // Settles on the hair again.
        let back = match mood {
            Some((Feeling::Furious, t)) => smooth((t - CAP[3]) / (CAP[4] - CAP[3])),
            _ => 0.0,
        };
        let ((_, q, p), (_, to_q, to_p)) = (now.to_scale_rotation_translation(), head.to_scale_rotation_translation());
        skel.put_hat(s, Affine3A::from_rotation_translation(q.slerp(to_q, back), p.lerp(to_p, back)));
    }
}

// Things beside the tee.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    /// A ship's bell on a post.
    Bell,
    /// A tall clock.
    Clock,
    /// A music stand.
    Stand,
}

/// The part of a prop that swings, and how it was last rung.
#[derive(Component)]
pub struct Swings(Prop, f32);

pub fn build(e: &mut EntityCommands, what: Prop, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let mut paint = |c: u32, rough: f32, metal: f32| {
        mats.add(StandardMaterial {
            base_color: crate::ui::kit::hue(c),
            perceptual_roughness: rough,
            metallic: metal,
            ..default()
        })
    };
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    match what {
        Prop::Bell => {
            let (wood, rope, brass, navy) =
                (paint(0x9A6A3C, 0.75, 0.0), paint(0xEFE4C8, 0.9, 0.0), paint(0xE0AC48, 0.25, 0.9), paint(0x22335C, 0.6, 0.0));
            let post = meshes.add(Cylinder::new(0.055, 1.24));
            let ring = meshes.add(Torus { minor_radius: 0.014, major_radius: 0.060 });
            let cap = meshes.add(Sphere::new(0.062));
            let arm = meshes.add(Cuboid::new(0.34, 0.055, 0.055));
            // Profile of a bell, from the crown to the lip.
            let line = [
                (0.0, 0.0),
                (0.030, -0.002),
                (0.048, -0.020),
                (0.056, -0.060),
                (0.062, -0.100),
                (0.078, -0.135),
                (0.096, -0.155),
                (0.092, -0.160),
                (0.070, -0.140),
                (0.0, -0.10),
            ];
            let bell = meshes.add(lathe(&line, 28));
            let clapper = meshes.add(Sphere::new(0.018));
            let cord = meshes.add(Cylinder::new(0.006, 0.20));
            e.with_children(|p| {
                p.spawn((Mesh3d(post), MeshMaterial3d(wood.clone()), Transform::from_xyz(0.0, 0.62, 0.0)));
                p.spawn((
                    Mesh3d(cap),
                    MeshMaterial3d(navy),
                    Transform::from_xyz(0.0, 1.25, 0.0).with_scale(Vec3::new(1.0, 0.55, 1.0)),
                ));
                for y in [0.40, 0.428, 0.456, 0.484, 0.92, 0.948] {
                    p.spawn((Mesh3d(ring.clone()), MeshMaterial3d(rope.clone()), Transform::from_xyz(0.0, y, 0.0)));
                }
                p.spawn((Mesh3d(arm), MeshMaterial3d(wood), Transform::from_xyz(0.15, 1.14, 0.0)));
                p.spawn((Swings(Prop::Bell, 9.0), Transform::from_xyz(0.25, 1.11, 0.0), Visibility::default())).with_children(
                    |p| {
                        p.spawn((Mesh3d(bell), MeshMaterial3d(brass.clone()), Transform::from_scale(Vec3::splat(1.25))));
                        p.spawn((Mesh3d(clapper), MeshMaterial3d(brass), Transform::from_xyz(0.0, -0.205, 0.0)));
                        p.spawn((Mesh3d(cord), MeshMaterial3d(rope), Transform::from_xyz(0.0, -0.31, 0.0)));
                    },
                );
            });
        }
        Prop::Stand => style_aria::stand_of_music(e, meshes, mats),
        Prop::Clock => {
            let (wood, dark, brass) = (paint(0x7A3F22, 0.45, 0.0), paint(0x3C2015, 0.6, 0.0), paint(0xE2B04E, 0.25, 0.9));
            let (white, ink) = (paint(0xFBF6E8, 0.4, 0.0), paint(0x2A2230, 0.5, 0.0));
            let mut part = |p: &mut ChildSpawnerCommands, size: Vec3, at: Vec3, m: &Handle<StandardMaterial>| {
                p.spawn((
                    Mesh3d(meshes.add(Cuboid::from_size(size))),
                    MeshMaterial3d(m.clone()),
                    Transform::from_translation(at),
                ));
            };
            e.with_children(|p| {
                part(p, v(0.40, 0.08, 0.26), v(0.0, 0.04, 0.0), &dark);
                part(p, v(0.36, 0.26, 0.23), v(0.0, 0.20, 0.0), &wood);
                part(p, v(0.38, 0.03, 0.25), v(0.0, 0.345, 0.0), &dark);
                // The case is open in front: two cheeks and a back.
                part(p, v(0.05, 0.66, 0.20), v(-0.115, 0.68, 0.0), &wood);
                part(p, v(0.05, 0.66, 0.20), v(0.115, 0.68, 0.0), &wood);
                part(p, v(0.20, 0.66, 0.03), v(0.0, 0.68, -0.085), &dark);
                part(p, v(0.38, 0.03, 0.25), v(0.0, 1.02, 0.0), &dark);
                part(p, v(0.35, 0.33, 0.22), v(0.0, 1.20, 0.0), &wood);
                part(p, v(0.42, 0.035, 0.27), v(0.0, 1.38, 0.0), &dark);
                part(p, v(0.26, 0.05, 0.20), v(0.0, 1.42, 0.0), &wood);
            });
            let dial = meshes.add(Cylinder::new(0.128, 0.012));
            let rim = meshes.add(Torus { minor_radius: 0.011, major_radius: 0.130 });
            let mark = meshes.add(Cuboid::new(0.010, 0.022, 0.003));
            let bob = meshes.add(Cylinder::new(0.050, 0.014));
            let rod = meshes.add(Cylinder::new(0.005, 0.48));
            let knob = meshes.add(Sphere::new(0.026));
            let hands =
                [(0.092, 0.010, -0.62f32), (0.062, 0.014, 1.05)].map(|(l, w, a)| (meshes.add(Cuboid::new(w, l, 0.003)), l, a));
            e.with_children(|p| {
                p.spawn((Mesh3d(dial), MeshMaterial3d(white), Transform::from_xyz(0.0, 1.20, 0.112).with_rotation(flat)));
                p.spawn((Mesh3d(rim), MeshMaterial3d(brass.clone()), Transform::from_xyz(0.0, 1.20, 0.116).with_rotation(flat)));
                for i in 0..12 {
                    let q = Quat::from_rotation_z(i as f32 * PI / 6.0);
                    let at = v(0.0, 1.20, 0.119) + q * Vec3::Y * 0.103;
                    p.spawn((
                        Mesh3d(mark.clone()),
                        MeshMaterial3d(ink.clone()),
                        Transform::from_translation(at).with_rotation(q),
                    ));
                }
                for (m, l, a) in hands {
                    let q = Quat::from_rotation_z(a);
                    let at = v(0.0, 1.20, 0.123) + q * Vec3::Y * l * 0.42;
                    p.spawn((Mesh3d(m), MeshMaterial3d(ink.clone()), Transform::from_translation(at).with_rotation(q)));
                }
                p.spawn((Mesh3d(knob), MeshMaterial3d(brass.clone()), Transform::from_xyz(0.0, 1.465, 0.0)));
                p.spawn((Swings(Prop::Clock, 0.0), Transform::from_xyz(0.0, 0.99, -0.02), Visibility::default())).with_children(
                    |p| {
                        p.spawn((Mesh3d(rod), MeshMaterial3d(brass.clone()), Transform::from_xyz(0.0, -0.24, 0.0)));
                        p.spawn((Mesh3d(bob), MeshMaterial3d(brass), Transform::from_xyz(0.0, -0.47, 0.0).with_rotation(flat)));
                    },
                );
            });
        }
    }
}

/// A shape turned on a lathe: radius and height, from the top down.
fn lathe(line: &[(f32, f32)], n: usize) -> Mesh {
    let (mut at, mut uv, mut index) = (vec![], vec![], vec![]);
    for (i, (r, y)) in line.iter().enumerate() {
        for j in 0..=n {
            let a = j as f32 / n as f32 * TAU;
            at.push([r * a.sin(), *y, r * a.cos()]);
            uv.push([j as f32 / n as f32, i as f32 / line.len() as f32]);
            if i > 0 && j > 0 {
                let (p, q) = (((i - 1) * (n + 1) + j) as u32, (i * (n + 1) + j) as u32);
                index.extend([p - 1, q - 1, q, p - 1, q, p]);
            }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(index))
        .with_computed_smooth_normals()
}

/// The pendulum keeps its own time. The bell rings for a good one.
fn swing_props(
    time: Res<Time>,
    mut moments: MessageReader<Moment>,
    mut q: Query<(&mut Swings, &mut Transform)>,
    mut play: MessageWriter<Play>,
) {
    let good = moments.read().any(|m| match m {
        Moment::Strike { club, contact, .. } => *club != Club::Putter && *contact == Contact::Perfect,
        Moment::HoleOver { to_par } => *to_par < 0,
        _ => false,
    });
    for (mut s, mut t) in &mut q {
        s.1 += time.delta_secs();
        if s.0 == Prop::Clock {
            t.rotation = Quat::from_rotation_z(0.115 * (s.1 * PI).sin());
            continue;
        }
        if good {
            s.1 = 0.0;
            play.write(Play("ship_bell"));
        }
        t.rotation = Quat::from_rotation_z(0.55 * (s.1 * 7.5).sin() * (-s.1 * 0.9).exp());
    }
}

/// The ticking of a swing, the horn and the alarm.
fn sounds(
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    mut play: MessageWriter<Play>,
    mut last: Local<(f32, f32)>,
) {
    let (Some(g), Some(round)) = (game, round) else { return };
    let style = book.golfer(&round.players[round.turn].golfer).style;
    if !matches!(style, SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria) || g.stage == Stage::Replay {
        return;
    }
    let (teeth, s) = match g.motion {
        Motion::Back(p) if g.club != Club::Putter && style == SwingStyle::Clockwork => (tick(p), 0.0),
        Motion::Feel(_, s) => (0.0, felt(&g, &round, s)),
        _ => (0.0, 0.0),
    };
    let was = std::mem::replace(&mut *last, (teeth, s));
    if teeth > was.0 {
        play.write(Play("clock_tick"));
    }
    let past = |t: f32| was.1 < t && s >= t && s - was.1 < 0.5;
    match g.motion {
        Motion::Feel(f @ (Feeling::Thrilled | Feeling::Record), _) if style == SwingStyle::Aria => {
            if past(style_aria::NOTE) {
                play.write(Play(if f == Feeling::Record { "aria_long" } else { "aria_note" }));
            }
        }
        Motion::Feel(Feeling::Thrilled, _) if style == SwingStyle::Punch && HORN.into_iter().any(past) => {
            play.write(Play("ship_horn"));
        }
        Motion::Feel(Feeling::Record, _) if style == SwingStyle::Punch && past(2.3) => _ = play.write(Play("ship_horn")),
        Motion::Feel(Feeling::Record, _) if (1..5).any(|i| past(0.30 + 0.34 * i as f32)) => _ = play.write(Play("clock_tick")),
        Motion::Feel(Feeling::Record, _) if past(NOON) => _ = play.write(Play("clock_alarm")),
        Motion::Feel(Feeling::Furious, _) if style == SwingStyle::Clockwork && past(WOUND) => _ = play.write(Play("clock_wind")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clockwork_stops_at_fixed_places() {
        let mut seen: Vec<f32> = (0..=100).map(|i| tick(i as f32 / 100.0)).collect();
        seen.dedup();
        assert_eq!(seen.len(), 7);
        assert_eq!((seen[0], seen[6]), (0.0, 1.0));
    }

    #[test]
    fn a_punch_stays_low() {
        let (low, high) =
            [SwingStyle::Punch, SwingStyle::Smooth].map(|s| Stance::new(Club::Iron7, "club_putter_v2", 0.95, s)).into();
        assert!(low.back(1.0).grip.y < high.back(1.0).grip.y - 0.3);
        assert!(low.through(0.8, 1.0).grip.y < 1.05);
    }
}
