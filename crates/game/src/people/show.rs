// SPDX-License-Identifier: Apache-2.0
//! Turns that belong to one golfer: celebrations, tempers and poses for the camera.

use super::{
    moves::*,
    rig::{Foot, Hand, Pose, play},
    style_c, style_d, style_e, style_f,
};
use crate::play::Feeling;
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use std::f32::consts::{PI, TAU};

/// An open hand in the air.
fn open(at: Vec3, palm: Vec3, fingers: Vec3) -> Hand {
    Hand { at, palm, fingers, curl: 0.12, ..default() }
}

/// On both knees, leaning back.
fn kneel(base: Pose) -> Pose {
    base.with(|p| {
        p.hips = v(0.0, -0.47, 0.02);
        p.hip = v(0.0, -10.0, 0.0);
        p.chest = v(0.0, -20.0, 0.0);
        p.look = v(0.0, 0.5, 1.0);
        p.feet =
            [Foot { at: v(0.20, 0.03, -0.40), yaw: 6.0, heel: 84.0 }, Foot { at: v(-0.20, 0.03, -0.40), yaw: -6.0, heel: 84.0 }];
        p.grip = v(0.56, 1.12, 0.10);
        p.shaft = v(0.35, 0.92, 0.0);
        p.hands[1] = fist(v(-0.56, 1.42, 0.10), v(-0.3, 1.0, 0.0));
    })
}

/// Gallops round on the club, then slides on the knees.
pub fn ride(t: f32) -> Pose {
    const LONG: f32 = 2.5;
    const MOUNT: f32 = 0.62;
    let glad = face(&[(LAUGH, 1.0), (JAW, 0.8), (BROWS, 0.7)]);
    let horse = |t: f32| {
        let step = t * 11.5;
        let turn = t / LONG;
        hold_club().with(|p| {
            p.face = glad;
            // A small ring, there and back, clear of the banner.
            p.root = v((turn * TAU).sin() * 0.42, (step).sin().abs() * 0.15, (1.0 - (turn * TAU).cos()) * 0.22 - 0.55);
            p.root_yaw = 34.0 * (turn * TAU).sin();
            for s in 0..2 {
                let a = step + s as f32 * 0.9;
                p.feet[s].at = v(if s == 0 { 0.17 } else { -0.17 }, a.sin().max(0.0) * 0.20, 0.12 + a.cos() * 0.22);
                p.feet[s].heel = a.sin().max(0.0) * 45.0;
            }
            p.hips.y = -0.12;
            p.hip.y = 6.0;
            p.chest = v(0.0, 6.0 + 9.0 * (step * 2.0).sin(), 0.0);
            // Astride the shaft, head of the club behind.
            p.grip = v(0.05, 0.84, 0.50);
            p.shaft = v(-0.05, -0.38, -0.92).normalize();
            // That arm goes round the open shirt.
            p.hands[0].elbow = v(1.6, 0.5, 0.0);
            p.club_face = v(0.0, 0.9, -0.4);
            let w = t * 10.0;
            p.hands[1] = fist(v(-0.30 + 0.20 * w.cos(), 1.80, 0.02 + 0.20 * w.sin()), v(0.0, 1.0, 0.0));
            p.look = v(0.05, 0.12, 1.0);
        })
    };
    // One leg over the club first.
    let over = |up: f32, side: f32| {
        horse(0.0).with(|p| {
            p.grip = v(0.10, 0.84, 0.44);
            p.shaft = v(-side, -0.42, -0.62).normalize();
            p.feet[1] = Foot { at: v(-0.26 - 0.10 * up, 0.62 * up, 0.22), yaw: -20.0, heel: 20.0 * up };
        })
    };
    if t < MOUNT {
        let keys = [
            (0.0, hold_club().with(|p| p.face = glad)),
            (0.26, over(1.0, 1.0).with(|p| p.shaft = v(-0.90, -0.42, 0.05))),
            (0.44, over(1.0, 0.35)),
            (MOUNT, horse(MOUNT)),
            (MOUNT + 0.1, horse(MOUNT + 0.1)),
        ];
        return play(&keys, t);
    }
    if t < LONG {
        return horse(t);
    }
    if t < LONG + MOUNT {
        // And off again the way he came.
        let end = slide(0.15).with(|p| p.root.z -= 0.55);
        let front = over(1.0, 1.0).with(|p| p.shaft = v(-0.90, -0.42, 0.15));
        let keys = [(0.0, horse(LONG)), (0.20, over(1.0, 0.35)), (0.40, front), (MOUNT, end)];
        return play(&keys, t - LONG);
    }
    slide(t - LONG - MOUNT + 0.15).with(|p| p.root.z -= 0.55)
}

/// A run, then down on both knees across the grass.
pub fn slide(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 1.0), (JAW, 0.9), (BROWS, 0.7)]));
    let down = kneel(base);
    let at = |p: Pose, z: f32, yaw: f32| {
        p.with(|p| {
            p.root.z = z;
            p.root_yaw = yaw;
        })
    };
    let leap = base.with(|p| {
        p.root.y = 0.10;
        p.hips.y = -0.12;
        p.chest.y = -8.0;
        p.feet[0].heel = 40.0;
        p.feet[1] = Foot { at: v(-0.16, 0.10, -0.30), yaw: 0.0, heel: 70.0 };
        p.hands[1] = fist(v(-0.42, 1.40, 0.27), v(-0.2, 1.0, 0.0));
        p.grip = v(0.48, 1.20, 0.15);
        p.shaft = v(0.4, 0.9, 0.0);
    });
    let pump = down.with(|p| {
        p.chest.y = 8.0;
        p.hands[1] = fist(v(-0.30, 1.10, 0.30), v(0.0, 0.7, 0.6));
        p.look = v(0.0, 0.1, 1.0);
        p.grip = v(0.44, 0.98, 0.24);
    });
    play(
        &[
            // The hand is up already, from shading his eyes.
            (0.0, at(base.with(|p| p.hands[1] = leap.hands[1]), -0.35, 0.0)),
            (0.22, at(leap, -0.20, 0.0)),
            (0.48, at(down, 0.10, 4.0)),
            (1.05, at(down, 0.62, -5.0)),
            (1.35, at(pump, 0.66, -5.0)),
            (1.60, at(down, 0.68, -5.0)),
            (1.85, at(pump, 0.68, -5.0)),
            (2.15, at(down, 0.68, -5.0)),
            (9.0, at(down, 0.68, -5.0)),
        ],
        t,
    )
}

/// It was all right. He is not going to say so.
pub fn sniff(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SMIRK, 1.0), (SMILE, 0.6), (BROWS, 0.4)]));
    let wipe = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.10, 1.47, 0.38), palm: v(0.2, 0.3, -1.0), fingers: v(0.9, 0.4, 0.1), curl: 0.6, ..default() };
        p.look = v(0.1, 0.05, 1.0);
        p.chest.x = 8.0;
    });
    let over = wipe.with(|p| {
        p.hands[1].at = v(0.06, 1.50, 0.37);
        p.look.x = 0.35;
    });
    play(&[(0.0, base), (0.45, wipe), (0.75, over), (1.0, over), (1.5, base), (9.0, base)], t)
}

/// Down on his hands and knees, a hand's width from the grass.
pub fn nose_to_nose(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(ANGRY, 0.9)]));
    let down = base.with(|p| {
        p.hips = v(0.0, -0.40, -0.26);
        p.hip = v(0.0, 58.0, 0.0);
        p.chest = v(0.0, 78.0, 0.0);
        p.look = v(0.0, -0.72, 0.7);
        p.feet =
            [Foot { at: v(0.24, 0.0, -0.02), yaw: 24.0, heel: 30.0 }, Foot { at: v(-0.24, 0.02, -0.36), yaw: -10.0, heel: 76.0 }];
        // He leans on the fist with the club in it, which lies on the ground.
        p.grip = v(0.10, 0.06, 0.56);
        p.shaft = v(0.35, -0.03, 0.93);
        p.hands[1] =
            Hand { at: v(-0.12, 0.40, 0.72), palm: v(0.5, -0.6, 0.0), fingers: v(0.1, -0.7, 0.7), curl: 0.6, ..default() };
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.35), (FROWN, 0.4)]);
    });
    let shout = down.with(|p| {
        p.hands[1].at.y -= 0.14;
        p.chest.y += 5.0;
        p.face[JAW] = 1.0;
    });
    let hush = down.with(|p| {
        p.look = v(0.35, -0.5, 0.8);
        p.tilt = 14.0;
        p.face = face(&[(ANGRY, 0.7), (SURPRISE, 0.4)]);
    });
    play(
        &[
            (0.0, base),
            (0.55, down),
            (0.80, shout),
            (0.98, down),
            (1.16, shout),
            (1.34, down),
            (1.52, shout),
            (1.9, hush),
            (2.6, hush),
            (2.85, shout),
            (3.1, down),
            (4.0, base),
            (9.0, base),
        ],
        t,
    )
}

/// Breaks the club over his knee. The knee loses.
pub fn snap(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(ANGRY, 1.0)]));
    let across = |y: f32, knee: f32| {
        base.with(|p| {
            p.hands[1].lock = 1.0;
            p.spread = 0.52;
            p.grip = v(0.40, y, 0.40);
            p.shaft = v(-1.0, 0.02, 0.0);
            p.club_face = v(0.0, 0.71, -0.71);
            p.feet[1] = Foot { at: v(-0.10, knee, 0.24), yaw: 0.0, heel: 26.0 };
            p.hips = v(0.05, -0.04, -0.03);
            p.chest = v(0.0, 14.0, 0.0);
            p.look = v(0.0, -0.35, 1.0);
            p.face = face(&[(ANGRY, 1.0), (JAW, 0.7)]);
        })
    };
    let up = across(1.16, 0.0).with(|p| p.chest.y = -4.0);
    let bang = across(0.92, 0.44);
    let ahead = base.with(|p| {
        p.grip = v(0.34, 1.16, 0.42);
        p.shaft = v(-0.20, 0.10, 0.97);
        p.club_face = up.club_face;
    });
    let hop = |s: f32| {
        base.with(|p| {
            // Holds the knee and hops.
            p.root = v(0.10 * s, 0.10, 0.0);
            p.feet[0].heel = 22.0;
            p.feet[1] = Foot { at: v(-0.10, 0.48, 0.18), yaw: 0.0, heel: 40.0 };
            p.hands[1] =
                Hand { at: v(-0.305, 0.93, 0.40), palm: v(1.0, -0.2, 0.0), fingers: v(-0.05, -0.2, 1.0), curl: 0.3, ..default() };
            p.chest = v(0.0, 24.0, 6.0 * s);
            p.look = v(0.2 * s, 0.35, 1.0);
            p.face = face(&[(SAD, 0.7), (JAW, 1.0), (SURPRISE, 0.4)]);
            p.grip = v(0.46, 1.0, 0.16);
            p.shaft = v(0.7, -0.5, 0.4);
        })
    };
    let low = |s: f32| hop(s).with(|p| p.root.y = 0.0);
    // The hand leaves the club over the knee, and comes to it from outside.
    let over = bang.mix(&hop(1.0), 0.4).with(|p| {
        p.hands[1] = Hand { lock: 0.0, at: v(-0.46, 1.14, 0.44), ..hop(1.0).hands[1] };
        p.feet[1].at.y = 0.34;
    });
    play(
        &[
            (0.0, base),
            // Up in front of him, away from the arms, then across.
            (0.24, ahead),
            (0.50, up),
            (0.65, up),
            (0.78, bang),
            (0.90, bang),
            (1.05, over),
            (1.2, hop(1.0)),
            (1.4, low(0.6)),
            (1.6, hop(-1.0)),
            (1.8, low(-0.6)),
            (2.0, hop(1.0)),
            (2.2, low(0.4)),
            (2.8, base.with(|p| p.face = face(&[(SAD, 0.6)]))),
            (9.0, base.with(|p| p.face = face(&[(SAD, 0.4)]))),
        ],
        t,
    )
}

/// Weight on one leg, a hand on the hip, chin level.
fn cover(side: f32) -> Pose {
    hold_club().with(|p| {
        p.hips = v(-0.075, -0.02, 0.0);
        p.hip = v(16.0 * side, 0.0, -11.0);
        p.chest = v(-14.0 * side, -5.0, 8.0);
        p.feet =
            [Foot { at: v(0.13, 0.0, 0.26), yaw: 26.0, heel: 14.0 }, Foot { at: v(-0.12, 0.0, 0.05), yaw: -16.0, heel: 0.0 }];
        p.hands[1] = hip_hand(1);
        p.hands[1].at += v(-0.115, 0.0, -0.05);
        p.grip = v(0.33, 0.93, 0.18);
        p.shaft = v(0.28, -0.90, 0.32);
        p.look = v(0.0, 0.02, 1.0);
        p.tilt = 7.0;
        p.face = face(&[(SMILE, 0.75), (SMIRK, 0.2)]);
    })
}

/// A hand on its way up from the hip, out in front of the shoulder.
fn rises(a: &Pose, b: &Pose) -> Pose {
    a.mix(b, 0.5).with(|p| {
        p.hands[1].at = v(-0.38, 1.24, 0.40);
        p.hands[1].palm = v(0.8, 0.2, -0.4);
        p.hands[1].fingers = v(0.1, 0.6, 0.8);
    })
}

/// A hand sweeps the hair back.
fn sweep(base: Pose, k: f32) -> Pose {
    base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.16, 1.58, 0.10).lerp(v(-0.36, 1.50, -0.16), k),
            palm: v(0.9, 0.0, -0.2),
            fingers: v(0.1, 0.75, -0.6).lerp(v(-0.8, 0.3, -0.5), k),
            curl: 0.2,
            ..default()
        };
        p.chest.x += 12.0 - 34.0 * k;
        p.look = v(0.42 - 0.62 * k, 0.05 + 0.14 * k, 1.0);
        p.tilt = 12.0 - 22.0 * k;
    })
}

pub fn hair_flick(t: f32) -> Pose {
    let base = cover(1.0);
    let (a, b) = (sweep(base, 0.0), sweep(base, 1.0));
    let start = hold_club();
    let up = rises(&start, &a);
    // Down again beside her, round the outside.
    let down = b.mix(&base, 0.5).with(|p| {
        p.hands[1] =
            Hand { at: v(-0.46, 1.26, 0.16), palm: v(0.5, -0.2, -0.8), fingers: v(-0.8, -0.5, 0.1), curl: 0.2, ..default() };
    });
    let keys = [(0.0, start), (0.24, up), (0.48, a), (0.62, a), (0.86, b), (1.3, b), (1.60, down), (1.9, base), (9.0, base)];
    play(&keys, t)
}

/// A hand over the eyes, one look through the fingers, and the smile is back on.
pub fn composure(t: f32) -> Pose {
    let base = cover(1.0);
    let hide = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.05, 1.57, 0.325), palm: v(0.1, 0.0, -1.0), fingers: v(0.75, 0.65, 0.0), curl: 0.12, ..default() };
        p.look = v(0.05, -0.28, 1.0);
        p.chest.y = 6.0;
        p.face = face(&[(SAD, 0.5), (0, 1.0), (1, 1.0)]);
    });
    let peek = hide.with(|p| {
        p.hands[1].at += v(-0.07, -0.05, 0.03);
        p.look = v(-0.1, 0.0, 1.0);
        p.tilt = -8.0;
        p.face = face(&[(SMIRK, 0.4), (0, 0.9), (BROWS, 0.8)]);
    });
    let (a, b) = (sweep(base, 0.0), sweep(base, 1.0));
    let keys = [
        (0.0, hold_club()),
        (0.4, hide),
        (1.2, hide),
        (1.45, peek),
        (1.95, peek),
        (2.25, a),
        (2.55, b),
        (3.0, b),
        (3.6, base),
        (9.0, base),
    ];
    play(&keys, t)
}

/// A blown kiss and a wink.
pub fn kiss(t: f32) -> Pose {
    kiss_from(hold_club(), t)
}

fn kiss_from(start: Pose, t: f32) -> Pose {
    let base = cover(1.0);
    let lips = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.05, 1.45, 0.28),
            palm: v(0.1, 0.35, -1.0),
            fingers: v(0.45, 0.9, 0.0),
            curl: 0.1,
            elbow: v(-1.2, -0.2, 0.5),
            ..default()
        };
        p.face = face(&[(SMIRK, 0.4), (0, 0.6), (1, 0.6)]);
    });
    let send = base.with(|p| {
        p.hands[1] = open(v(-0.26, 1.42, 0.56), v(0.1, 1.0, -0.2), v(-0.15, 0.25, 1.0));
        p.chest = v(6.0, 5.0, -4.0);
        p.tilt = -9.0;
        p.face = face(&[(SMILE, 1.0), (0, 1.0), (BROWS, 0.3)]);
    });
    let after = send.with(|p| p.face[0] = 0.0);
    let up = rises(&start, &lips);
    let keys =
        [(0.0, start), (0.24, up), (0.50, lips), (0.75, lips), (1.05, send), (1.5, send), (1.7, after), (2.4, base), (9.0, base)];
    play(&keys, t)
}

/// Twirls the club, flicks her hair and takes the cover.
pub fn headline(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 0.9), (BROWS, 0.5)]));
    // The club turns in the hand, like a baton.
    let spin = |a: f32| {
        base.with(|p| {
            // The arm out to the side: the circle stands an arm's length away from her.
            p.grip = v(0.60, 1.32, 0.14);
            p.shaft = v(0.22, a.cos(), a.sin()).normalize();
            p.club_face = v(0.0, -a.sin(), a.cos());
            p.baton = 1.0;
            p.hands[1] = open(v(-0.52, 1.34, 0.34), v(0.0, 0.4, 1.0), v(-0.75, 0.75, 0.1));
            p.look = v(0.25, 0.10, 1.0);
        })
    };
    let peak = cover(1.0).with(|p| {
        p.grip = v(0.46, 1.56, 0.20);
        p.shaft = v(0.12, 0.99, 0.0);
        p.chest.z = 12.0;
        p.look = v(-0.05, 0.12, 1.0);
        p.face = face(&[(LAUGH, 0.8), (SMILE, 0.4)]);
    });
    let wink = peak.with(|p| p.face = face(&[(SMILE, 1.0), (0, 1.0), (SMIRK, 0.3)]));
    if t < 0.30 {
        // The club comes down first, then out to the side.
        return play(&[(0.0, base), (0.30, spin(PI / 2.0))], t);
    }
    if t < 0.95 {
        return spin(TAU * (0.25 + 1.25 * (t - 0.30) / 0.65));
    }
    let u = t - 0.95;
    let rest = peak.with(|p| p.face = face(&[(SMILE, 1.0)]));
    play(
        &[
            (0.0, spin(PI)),
            (0.35, sweep(peak, 0.0)),
            (0.60, sweep(peak, 1.0)),
            (0.95, sweep(peak, 1.0)),
            (1.35, peak),
            (1.90, wink),
            (2.25, wink),
            (2.45, rest),
            (3.0, rest),
            (9.0, rest),
        ],
        u,
    )
}

/// She writes it in the air, underlines it twice, and only then jumps.
pub fn eureka(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SURPRISE, 0.5), (SMILE, 0.6), (BROWS, 0.8)]));
    let pen = |x: f32, y: f32| {
        base.with(|p| {
            p.hands[1] = Hand { at: v(x, y, 0.46), palm: v(0.6, -0.4, 0.0), fingers: v(0.1, 0.5, 0.85), curl: 0.6, ..default() };
            p.hands[1].elbow = v(-1.4, 0.4, 1.8);
            p.look = v(x * 0.6, 0.02, 1.0);
        })
    };
    let air = base.with(|p| {
        p.root.y = 0.26;
        p.hands[1] = fist(v(-0.30, 1.86, 0.10), v(0.0, 1.0, 0.0));
        p.grip = v(0.36, 1.36, 0.14);
        p.shaft = v(0.18, 0.97, 0.0);
        p.feet[0].heel = 40.0;
        p.feet[1] = Foot { at: v(-0.14, 0.12, -0.22), yaw: 0.0, heel: 60.0 };
        p.face = face(&[(LAUGH, 1.0), (JAW, 0.5), (BROWS, 0.6)]);
    });
    let land = air.with(|p| {
        p.root.y = 0.0;
        p.hips.y = -0.11;
        p.chest.y = 14.0;
        p.feet = base.feet;
    });
    // From the board up past the shoulder, and down from there on the outside.
    let past = |y: f32| {
        land.with(|p| {
            p.hands[1] = fist(v(-0.46, y, 0.34), v(0.1, 1.0, 0.1));
        })
    };
    play(
        &[
            (0.0, base),
            (0.25, pen(-0.36, 1.30)),
            (0.50, pen(0.10, 1.32)),
            (0.68, pen(-0.34, 1.18)),
            (0.92, pen(0.12, 1.20)),
            (1.06, past(1.42)),
            (1.2, land),
            (1.42, air),
            (1.64, land),
            (1.86, air),
            (2.08, land),
            (2.30, air),
            (2.52, land),
            (2.76, past(1.35)),
            (3.0, base.with(|p| p.face = face(&[(LAUGH, 0.9)]))),
            (9.0, base.with(|p| p.face = face(&[(SMILE, 0.9)]))),
        ],
        t,
    )
}

/// How somebody arrives in the menus: how long it takes, and the pose at each moment of it.
/// It moves at once, starts at 0 and may be cut short at any moment.
pub struct Entrance {
    pub long: f32,
    pub pose: fn(f32) -> Pose,
}

/// Every style has its own.
pub fn entrance(style: SwingStyle) -> Entrance {
    match style {
        SwingStyle::Elegant => Entrance { long: 1.1, pose: turn_round },
        SwingStyle::SlapShot => Entrance { long: 1.2, pose: skid },
        SwingStyle::Smooth => Entrance { long: 2.1, pose: jog_in },
        SwingStyle::Punch => Entrance { long: super::style_b::ENTER, pose: super::style_b::dock },
        SwingStyle::Aria => Entrance { long: super::style_b::ENTER, pose: super::style_aria::enter },
        SwingStyle::Clockwork => Entrance { long: super::style_b::ENTER, pose: super::style_b::strike },
        SwingStyle::Whirl => Entrance { long: style_d::ENTRANCE, pose: style_d::drop_in },
        SwingStyle::Flourish => Entrance { long: style_d::ENTRANCE, pose: style_d::appear },
        SwingStyle::Prowl => style_e::STALK,
        SwingStyle::Spring => style_e::SKIP,
        SwingStyle::Drive => style_f::WALK,
        SwingStyle::Still => style_f::ARRIVE,
        SwingStyle::Flow => Entrance { long: 2.35, pose: style_c::whirl },
        SwingStyle::Axe => Entrance { long: 2.1, pose: style_c::chop },
    }
}

/// What somebody on show in the menus does, seconds since they came, and how fast to follow it.
/// `quiet` leaves out the entrance.
pub fn on_show(style: SwingStyle, t: f32, quiet: bool) -> (Pose, f32) {
    let come = entrance(style);
    if t < come.long && !quiet {
        return ((come.pose)(t), 30.0);
    }
    (linger(style, if quiet { t } else { t - come.long }), 8.0)
}

/// Waiting to be chosen.
fn linger(style: SwingStyle, t: f32) -> Pose {
    let mut p = match style {
        SwingStyle::Elegant => catwalk(t),
        SwingStyle::SlapShot => loiter(t),
        SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria => super::style_b::idle_b(style, t).0,
        SwingStyle::Whirl | SwingStyle::Flourish => style_d::show(style, t),
        SwingStyle::Prowl | SwingStyle::Spring => style_e::show(style, t),
        SwingStyle::Drive | SwingStyle::Still => style_f::show(style, t),
        SwingStyle::Smooth => match t.rem_euclid(9.6) {
            u if u < 2.0 => on_toes(u, 1.0),
            u if u < 4.2 => feel(style, Feeling::Pleased, u - 2.0, 0),
            u if u < 5.2 => wait(style, t),
            u if u < 7.4 => on_toes(u - 5.2, -1.0),
            u if u < 9.2 => feel(style, Feeling::Calm, u - 7.4, 0),
            _ => wait(style, t),
        },
        SwingStyle::Flow | SwingStyle::Axe => super::style_c::stroll(style, t).unwrap_or_else(|| wait(style, t)),
    };
    if matches!(style, SwingStyle::Flourish | SwingStyle::Prowl | SwingStyle::Spring | SwingStyle::Axe | SwingStyle::Aria) {
        beside_page(&mut p);
    }
    p.face[SMILE] = p.face[SMILE].max(if style == SwingStyle::SlapShot { 0.0 } else { 0.45 });
    p
}

/// Turns a club that would reach behind the page towards the one who looks.
fn beside_page(p: &mut Pose) {
    const LONG: f32 = 1.16;
    let turn = Quat::from_rotation_y(p.root_yaw.to_radians());
    let way = turn * p.shaft.normalize_or(Vec3::NEG_Y);
    let hand = p.root + turn * p.grip;
    // The nearer its head comes, the less there is beside the page.
    let page = 0.87 - 0.30 * (hand.z + LONG * (1.0 - way.y * way.y).max(0.0).sqrt());
    let most = (page - hand.x) / LONG;
    if way.x <= most || p.stands > 0.0 {
        return;
    }
    let flat = way.xz().length();
    let x = most.clamp(-flat, flat);
    let bent = v(x, way.y, (flat * flat - x * x).max(0.0).sqrt());
    let by = turn.inverse() * Quat::from_rotation_arc(way, bent) * turn;
    (p.shaft, p.club_face) = (by * p.shaft, by * p.club_face);
}

/// Cannot wait to play: rocks from foot to foot, the free hand on the hip or swinging along.
fn on_toes(t: f32, side: f32) -> Pose {
    let a = t * 7.5;
    let k = smooth(t / 0.25);
    hold_club().with(|p| {
        let rock = a.sin() * side * k;
        p.root.y = 0.018 * (1.0 - (a * 2.0).cos()) * k;
        p.hips.x = 0.035 * rock;
        p.hip.z = 4.0 * rock;
        p.chest = v(9.0 * rock, 3.0, -3.0 * rock);
        p.tilt = 5.0 * rock;
        p.feet[0].heel = 26.0 * (-rock).max(0.0);
        p.feet[1].heel = 26.0 * rock.max(0.0);
        p.hands[1] = if side > 0.0 {
            // On the hip, not in it.
            let hand = hip_hand(1);
            Hand { at: hand.at + v(-0.075 + p.hips.x, 0.0, 0.0), ..hand }
        } else {
            fist(v(-0.30, 1.12 + 0.05 * rock, 0.20), v(0.3, 0.8, 0.5))
        };
        p.look = v(0.12 * rock, 0.02, 1.0);
        p.face = face(&[(SMILE, 0.9), (BROWS, 0.3)]);
    })
}

/// Jogs in, hops round to the camera, twirls the club in her hand and waves.
fn jog_in(t: f32) -> Pose {
    const STOP: f32 = 0.62;
    const SPIN: (f32, f32) = (0.98, 1.52);
    let glad = face(&[(SMILE, 1.0), (BROWS, 0.4)]);
    let base = hold_club().with(|p| p.face = glad);
    let jog = |t: f32| {
        let a = 1.2 + t * 13.0;
        base.with(|p| {
            let to_go = 1.0 - t / STOP;
            p.root = v(-0.95 * to_go, 0.05 * (a * 2.0).sin().abs(), -0.10 * to_go);
            p.root_yaw = 62.0;
            p.hips.y = -0.05;
            p.hip.y = 10.0;
            p.chest = v(9.0 * a.sin(), 8.0, 0.0);
            for s in 0..2 {
                let a = a + s as f32 * PI;
                p.feet[s] = Foot {
                    at: v(if s == 0 { 0.10 } else { -0.10 }, a.sin().max(0.0) * 0.20, 0.02 + a.cos() * 0.26),
                    yaw: 0.0,
                    heel: a.sin().max(0.0) * 50.0,
                };
            }
            p.hands[1] = fist(v(-0.27, 1.05 + 0.06 * a.sin(), 0.14 + 0.18 * a.cos()), v(0.2, 0.5, 0.8));
            p.grip = v(0.32, 0.93, 0.16 - 0.05 * a.cos());
            p.look = v(-0.45, 0.02, 0.9);
        })
    };
    // The arm out to the side, and the club turns in the hand there, an arm's length away from her.
    let twirl = |a: f32| {
        base.with(|p| {
            p.grip = v(0.60, 1.20, 0.16);
            p.shaft = v(0.22, -a.cos(), a.sin()).normalize();
            p.club_face = v(0.0, a.sin(), a.cos());
            p.baton = 1.0;
            p.hands[1] = open(v(-0.36, 1.00, 0.22), v(0.3, 0.2, 0.9), v(-0.5, 0.6, 0.5));
            p.look = v(0.55, 0.05, 0.85);
        })
    };
    let ready = twirl(0.0);
    let hop = ready.with(|p| {
        p.root.y = 0.13;
        p.root_yaw = 22.0;
        p.hips.y = -0.03;
        p.feet[0].heel = 34.0;
        p.feet[1].heel = 40.0;
        p.feet[1].at.z = -0.02;
        p.grip = v(0.50, 1.08, 0.16);
    });
    let land = ready.with(|p| {
        p.hips.y = -0.07;
        p.chest.y = 6.0;
    });
    if t > SPIN.0 && t < SPIN.1 {
        let u = (t - SPIN.0) / (SPIN.1 - SPIN.0);
        return twirl(TAU * u * u * (3.0 - 2.0 * u)).with(|p| p.hips.y = -0.05 * (1.0 - u));
    }
    let wave = |x: f32| {
        base.with(|p| {
            p.hands[1] = open(v(-0.38 + x, 1.62, 0.18), v(0.0, 0.0, 1.0), v(x * 2.0, 1.0, 0.0));
            p.tilt = 7.0;
            p.look = v(0.0, 0.03, 1.0);
        })
    };
    let aside = ready.with(|p| {
        p.baton = 0.6;
        p.grip = v(0.48, 1.06, 0.14);
        p.shaft = v(0.32, -0.80, 0.40).normalize();
        p.hands[1] = open(v(-0.42, 1.40, 0.20), v(0.0, 0.0, 1.0), v(-0.2, 1.0, 0.0));
    });
    if t < STOP {
        return jog(t);
    }
    if t < SPIN.0 {
        return play(&[(STOP, jog(STOP)), (0.76, hop), (0.90, land), (SPIN.0, ready)], t);
    }
    play(&[(SPIN.1, ready), (1.66, aside), (1.80, wave(0.05)), (1.95, wave(-0.05)), (2.10, wave(0.05))], t)
}

/// From over her shoulder to the camera.
fn turn_round(t: f32) -> Pose {
    let look = cover(1.0);
    let away = look.with(|p| {
        p.root_yaw = 70.0;
        p.look = v(-0.6, 0.02, 0.8);
        p.face = face(&[(SMIRK, 0.4), (SMILE, 0.6)]);
    });
    play(&[(0.0, away), (0.75, look.with(|p| p.root_yaw = -8.0)), (1.1, look)], t)
}

/// Slides in sideways and only just stops.
fn skid(t: f32) -> Pose {
    let end = loiter(0.0);
    let low = |x: f32, yaw: f32, lean: f32| {
        end.with(|p| {
            p.root.x = x;
            p.root_yaw = yaw;
            p.hips.y = -0.13;
            p.chest.z = lean;
            p.feet[0].at.x = 0.26;
            p.feet[1].at.x = -0.26;
            p.hands[1] = open(v(-0.55, 1.25, 0.05), v(0.0, -1.0, 0.0), v(-1.0, 0.2, 0.0));
            p.face = face(&[(SURPRISE, 0.6), (JAW, 0.5)]);
        })
    };
    play(&[(0.0, low(-0.9, 40.0, 14.0)), (0.45, low(-0.05, 30.0, 16.0)), (0.7, low(0.04, 8.0, -12.0)), (1.2, end)], t)
}

/// On the select screen.
fn catwalk(t: f32) -> Pose {
    let look = cover(1.0);
    let turned = cover(-1.0).with(|p| {
        // Shoulder first, eyes back to the camera.
        p.root_yaw = 58.0;
        p.chest = v(-20.0, -4.0, 5.0);
        p.grip = v(0.30, 1.12, 0.22);
        p.shaft = v(0.10, 0.70, -0.70);
        p.look = v(-0.85, 0.02, 0.55);
        p.tilt = -8.0;
        p.face = face(&[(SMILE, 0.9), (SMIRK, 0.3)]);
    });
    let lean = cover(1.0).with(|p| {
        // Both hands on the club in front.
        p.hands[1].lock = 1.0;
        p.grip = v(0.05, 0.99, 0.43);
        p.hands[0].elbow = v(0.6, 0.0, 0.2);
        p.shaft = v(0.05, -0.99, 0.12);
        p.chest = v(-10.0, 7.0, 6.0);
        p.tilt = 12.0;
        p.face = face(&[(SMILE, 0.6), (BROWS, 0.4)]);
    });
    let round = lean.mix(&turned, 0.5).with(|p| {
        p.hands[1].lock = 0.0;
        p.hands[1].at = v(-0.44, 0.98, 0.46);
        p.grip = v(0.26, 1.04, 0.44);
        p.hands[0].elbow = v(1.0, 0.0, 0.3);
    });
    // The hand leaves the club round the outside.
    let lets_go = lean.mix(&look, 0.5).with(|p| {
        p.hands[1].lock = 0.0;
        p.hands[1].at = v(-0.38, 1.00, 0.36);
        p.hands[1].elbow = v(-1.0, 0.0, 0.0);
        p.shaft = v(0.15, -0.95, 0.28);
        p.grip = v(0.20, 0.98, 0.34);
    });
    let u = t.rem_euclid(17.0);
    let turn = |k: f32| look.mix(&turned, k);
    if (6.4..9.6).contains(&u) {
        return kiss_from(look, u - 6.4);
    }
    play(
        &[
            (0.0, look),
            (2.6, look),
            (2.9, rises(&look, &sweep(look, 0.0))),
            (3.2, sweep(look, 0.0)),
            (3.5, sweep(look, 1.0)),
            (4.0, sweep(look, 1.0)),
            (4.7, look),
            (6.4, look),
            (9.6, look),
            (10.4, turn(1.0)),
            (12.6, turn(1.0)),
            (13.0, round),
            (13.4, lean),
            (15.6, lean),
            (16.2, lets_go),
            (17.0, look),
        ],
        u,
    )
}

/// He does not know what to do with his hands.
fn loiter(t: f32) -> Pose {
    let mut base = wait(SwingStyle::SlapShot, t);
    base.grip = v(0.22, 1.38, 0.34);
    base.shaft = v(0.10, 0.60, -0.78).normalize();
    base.hands[0].elbow = v(0.0, -0.9, 0.9);
    base.face = face(&[(SMIRK, 1.0), (SMILE, 0.6)]);
    let scratch = |s: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.07 + 0.02 * s, 1.76, 0.0),
                palm: v(0.4, -0.8, 0.0),
                fingers: v(0.6, 0.5, -0.4),
                curl: 0.45,
                ..default()
            };
            p.tilt = 10.0;
        })
    };
    // Stickhandles a ball that is not there.
    let deke = |x: f32| {
        base.with(|p| {
            p.hands[0].elbow = Vec3::ZERO;
            p.hands[1].lock = 1.0;
            p.baton = 0.70;
            p.spread = 0.26;
            p.hips = v(-x * 0.10, -0.26, -0.16);
            p.hip.y = 22.0;
            p.chest = v(12.0 * x, 42.0, 0.0);
            p.grip = v(0.26 + 0.04 * x, 0.86, 0.30);
            p.shaft = v(-0.56 + 0.22 * x, -0.76, 0.78);
            p.club_face = v(0.65, 0.0, 0.75);
            p.look = v(0.1 * x, -0.05, 1.0);
            p.feet[0].at.x = 0.30;
            p.feet[1].at.x = -0.30;
            p.face = face(&[(SMIRK, 0.8), (JAW, 0.35)]);
        })
    };
    // Out in front of the jersey first.
    let ready = base.mix(&deke(1.0), 0.5).with(|p| {
        p.baton = 0.0;
        p.hands[1].lock = 0.0;
        p.hands[1].at = v(-0.34, 1.00, 0.44);
        p.grip = v(0.28, 1.04, 0.50);
        p.shaft = v(0.45, 0.10, 0.88);
        p.hands[0].elbow = v(1.0, 0.0, 0.3);
    });
    let salute = base.with(|p| {
        p.hands[1] = fist(v(-0.40, 1.42, 0.30), v(-0.1, 1.0, 0.1));
        p.face = face(&[(LAUGH, 0.9), (JAW, 0.8)]);
        p.look.y = 0.1;
    });
    let u = t.rem_euclid(10.4);
    play(
        &[
            (0.0, base),
            (0.5, scratch(0.0)),
            (0.7, scratch(1.0)),
            (0.9, scratch(-1.0)),
            (1.1, scratch(1.0)),
            (1.3, scratch(-1.0)),
            (1.9, base),
            (2.7, base),
            (3.0, ready),
            (3.3, deke(1.0)),
            (3.6, deke(-1.0)),
            (3.9, deke(1.0)),
            (4.2, deke(-1.0)),
            (4.5, deke(1.0)),
            (4.8, deke(-1.0)),
            (5.15, ready),
            (5.65, base),
            (6.4, base),
            (6.8, salute),
            (8.0, salute),
            (8.7, base),
            (9.6, base.with(|p| p.look = v(0.7, 0.05, 0.7))),
            (10.4, base),
        ],
        u,
    )
}

/// Seconds until the boot meets the bag.
pub const KICK: f32 = 0.98;

/// Turns on the bag behind him, kicks it, and finds out what was in it.
pub fn boot(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(ANGRY, 0.9)]));
    let turned = base.with(|p| {
        p.root = v(-0.10, 0.0, -0.45);
        p.root_yaw = 120.0;
        p.chest.y = 14.0;
        p.feet[1] = Foot { at: v(-0.12, 0.02, 0.26), yaw: 0.0, heel: 10.0 };
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.5)]);
        p.look = v(0.0, -0.4, 0.9);
    });
    let back = turned.with(|p| {
        p.root = v(-0.28, 0.0, -0.78);
        p.root_yaw = 140.0;
        p.chest.y = 20.0;
        p.hips.y = -0.05;
        p.feet = [Foot { at: v(0.10, 0.0, 0.10), yaw: 8.0, heel: 0.0 }, Foot { at: v(-0.12, 0.34, -0.46), yaw: 0.0, heel: 62.0 }];
    });
    let kick = back.with(|p| {
        p.chest.y = -12.0;
        p.feet[1] = Foot { at: v(-0.08, 0.40, 0.62), yaw: 0.0, heel: -14.0 };
        p.hands[1] = fist(v(-0.52, 1.24, -0.08), v(0.0, 0.8, 0.4));
        p.face = face(&[(ANGRY, 1.0), (JAW, 1.0)]);
    });
    // One foot in the hand, the other one hops.
    let hop = |up: f32, yaw: f32| {
        kick.with(|p| {
            p.root = v(-0.24, up, -0.70);
            p.root_yaw = yaw;
            p.hips.y = -0.03;
            p.chest.y = 26.0;
            p.look = v(0.0, 0.1, 1.0);
            p.feet = [
                Foot { at: v(0.04, 0.0, 0.0), yaw: 5.0, heel: if up > 0.03 { 28.0 } else { 0.0 } },
                Foot { at: v(-0.06, 0.56, 0.24), yaw: 24.0, heel: 20.0 },
            ];
            p.hands[1] =
                Hand { at: v(-0.26, 0.66, 0.24), palm: v(1.0, -0.1, 0.1), fingers: v(0.2, -0.6, 0.8), curl: 0.5, ..default() };
            p.face = face(&[(SURPRISE, 0.6), (SAD, 0.7), (JAW, 0.8)]);
        })
    };
    let done = base.with(|p| {
        p.root = v(-0.16, 0.0, -0.40);
        p.root_yaw = 20.0;
        p.face = face(&[(SAD, 0.8), (FROWN, 0.5)]);
        p.look = v(0.0, -0.25, 1.0);
    });
    let mut keys = vec![(0.0, base), (0.45, turned), (0.80, back), (KICK, kick), (1.12, kick)];
    for i in 0..4 {
        let (at, yaw) = (1.35 + i as f32 * 0.42, 110.0 - i as f32 * 32.0);
        keys.extend([(at, hop(0.0, yaw)), (at + 0.20, hop(0.13, yaw - 16.0))]);
    }
    keys.extend([(3.15, hop(0.0, -8.0)), (3.7, done), (9.0, done)]);
    // He turns round in two steps and stands on the left foot for the kick, hops from there, and puts one foot down after
    // the other in the end: a foot that stands does not slide.
    let mut p = play(&keys, t);
    let (first, last) = (hop(0.0, 110.0), hop(0.0, -8.0));
    let steps: [(usize, &Pose, &Pose, f32, f32, f32); 5] = [
        (1, &base, &turned, 0.02, 0.22, 0.45),
        (0, &base, &back, 0.24, 0.44, 1.14),
        (0, &back, &first, 1.14, 1.34, 1.36),
        (1, &last, &done, 3.15, 3.38, 9.0),
        (0, &last, &done, 3.40, 3.62, 9.0),
    ];
    for (s, from, to, start, down, until) in steps {
        let begin = if start < 1.0 { 0.0 } else { 3.15_f32.min(start) };
        if (begin..until).contains(&t) {
            let u = ((t - start) / (down - start)).clamp(0.0, 1.0);
            let k = u * u * (3.0 - 2.0 * u);
            let ((a, old), (b, new)) = (from.stands(s), to.stands(s));
            let at = a.lerp(b, k) + Vec3::Y * 0.09 * (PI * u).sin();
            p.feet[s] = Foot {
                at: Quat::from_rotation_y(-p.root_yaw.to_radians()) * (at - p.root),
                yaw: old + (new - old) * k - p.root_yaw,
                heel: 24.0 * (PI * u).sin(),
            };
        }
    }
    p
}

/// The flag in a headlock. It fights back.
pub fn wrestle(t: f32) -> Pose {
    let base = hold_club().with(|p| {
        p.feet =
            [Foot { at: v(0.26, 0.0, 0.10), yaw: 22.0, heel: 0.0 }, Foot { at: v(-0.26, 0.0, -0.10), yaw: -22.0, heel: 0.0 }];
        p.hips.y = -0.07;
        // Beside his face, not before it.
        p.grip = v(0.24, 1.22, 0.52);
        p.shaft = v(0.10, -0.99, -0.06);
        p.hands[1].lock = 1.0;
        (p.hands[0].elbow, p.hands[1].elbow) = (v(0.8, 0.1, 0.2), v(-0.8, 0.1, 0.2));
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.5)]);
    });
    let lean = |side: f32, down: f32| {
        base.with(|p| {
            p.hips = v(0.07 * side, -0.10 - 0.10 * down, 0.0);
            p.chest = v(-24.0 * side, 12.0 + 18.0 * down, 16.0 * side);
            p.hip = v(-10.0 * side, 4.0, 5.0 * side);
            // The top goes past the face, not into it.
            p.grip = v(0.20 + 0.03 * side, 1.20 - 0.10 * down, 0.565);
            p.shaft = if side > 0.0 { v(-0.42, -0.90, 0.0) } else { v(-0.10, -0.80, 0.09) }.normalize();
            p.tilt = 18.0 * side;
            p.root_yaw = 26.0 * side;
            p.feet[if side > 0.0 { 1 } else { 0 }].heel = 32.0;
        })
    };
    // It wins: bent over backwards, arms full of flag.
    let loses = lean(-1.0, 0.0).with(|p| {
        p.chest = v(16.0, -26.0, -12.0);
        p.grip = v(0.27, 1.16, 0.63);
        p.hips = v(-0.04, -0.16, 0.10);
        p.look = v(0.0, 0.6, 0.8);
        p.face = face(&[(SURPRISE, 0.9), (JAW, 0.7)]);
    });
    let pats = base.with(|p| {
        p.grip = v(0.36, 1.20, 0.43);
        p.shaft = v(0.03, -1.0, -0.03);
        p.hands[1].lock = 0.0;
        // A flat hand on the pole above the other.
        p.hands[1] = open(v(0.30, 1.36, 0.47), v(1.0, 0.0, 0.1), v(0.1, 0.75, 0.65));
        p.look = v(0.25, 0.1, 1.0);
        p.face = face(&[(SMILE, 0.7), (BROWS, 0.7)]);
    });
    let frees = lean(1.0, 0.6).with(|p| {
        p.hands[1].lock = 0.0;
        p.hands[1] = open(v(0.02, 1.10, 0.56), v(1.0, 0.0, 0.1), v(0.2, 0.3, 0.9));
    });
    let round = lean(1.0, 0.6).mix(&pats, 0.5).with(|p| {
        p.grip = v(0.42, 1.22, 0.50);
        p.hands[1].at = v(-0.12, 1.22, 0.50);
        p.hands[1].lock = 0.0;
        // The top away from his head.
        p.shaft = v(-0.16, -0.98, -0.05).normalize();
    });
    play(
        &[
            (0.0, base),
            (0.35, lean(1.0, 0.3)),
            (0.70, lean(-1.0, 0.8)),
            (1.05, lean(1.0, 1.0)),
            (1.40, lean(-1.0, 0.4)),
            (1.80, loses),
            (2.30, loses),
            (2.64, lean(1.0, 0.6)),
            // One hand lets go while it still reaches, then the pole comes round in front of the jersey.
            (2.82, frees),
            (3.02, round),
            (3.24, pats),
            (3.47, pats.with(|p| p.hands[1].at.x -= 0.09)),
            (3.70, pats),
            (9.0, pats),
        ],
        t,
    )
    .with(|p| {
        // Turned in the hands until both wrists are at ease.
        let shaft = p.shaft.normalize();
        p.club_face = Quat::from_axis_angle(shaft, 1.75) * Vec3::X.reject_from(shaft).normalize();
    })
}

/// Seconds the juggling takes.
pub const JUGGLE: f32 = 3.5;

/// Three taps on the wedge, one high one, and it is hit out of the air behind her back.
pub fn juggle(t: f32) -> (Pose, Option<super::act::Spare>) {
    use super::act::Spare;
    let hold = hold_club().with(|p| {
        p.grip = v(0.08, 1.02, 0.40);
        p.shaft = v(0.55, -0.10, 0.83).normalize();
        p.club_face = v(0.0, 1.0, 0.10);
        p.hands[1] = open(v(-0.46, 1.10, 0.14), v(0.0, -1.0, 0.0), v(-0.8, 0.1, 0.5));
        p.hips = v(-0.05, -0.02, 0.0);
        p.hip = v(8.0, 0.0, -8.0);
        p.feet[0] = Foot { at: v(0.14, 0.0, 0.16), yaw: 22.0, heel: 8.0 };
        p.look = v(0.35, -0.12, 0.9);
        p.face = face(&[(SMIRK, 0.8), (SMILE, 0.4)]);
    });
    // Where the club meets it at last, a backhand down the hole.
    let met = v(0.27, 1.0, 1.22);
    let strike = hold.with(|p| {
        p.grip = v(0.02, 1.06, 0.42);
        p.shaft = v(-0.64, -0.05, 0.77).normalize();
        p.club_face = v(0.77, 0.0, 0.64);
        p.chest = v(-8.0, 4.0, 0.0);
        p.look = v(-0.2, 0.0, 1.0);
        p.root_yaw = 40.0;
    });
    let start = 0.45;
    // Each flight: when it starts and how long it takes.
    let taps = [(0.45, 0.44), (0.89, 0.44), (1.33, 0.44), (1.77, 0.80)];
    let hit = 2.57;
    if t < start {
        return (play(&[(0.0, hold_club()), (0.35, hold), (9.0, hold)], t), Some(Spare::Over(0.0)));
    }
    if t < hit {
        let (at, long) = *taps.iter().rev().find(|x| t >= x.0).unwrap_or(&taps[0]);
        let u = t - at;
        let h = 4.9 * u * (long - u);
        let near = u.min(long - u);
        let mut p = hold;
        // The club gives a little nudge at every touch.
        p.grip.y += 0.035 * (1.0 - near / 0.10).max(0.0);
        p.look.y = -0.12 + h * 0.75;
        if at > 1.7 {
            // She turns to the target while it is up and winds up across her chest.
            let round = hold.with(|p| {
                p.grip = v(-0.14, 1.16, 0.42);
                p.shaft = v(-0.95, 0.25, -0.05).normalize();
                p.club_face = Vec3::Z;
                p.chest = v(-30.0, 6.0, 0.0);
                p.look = v(0.0, 0.45, 0.9);
                p.root_yaw = 40.0;
            });
            p = play(&[(0.0, p), (0.56, round), (0.68, round), (long, strike), (9.0, strike)], u);
            let from = v(0.56, 1.0 + h, 1.12);
            return (p, Some(Spare::At(from.lerp(met.with_y(1.0 + h), smooth(u / long)))));
        }
        return (p, Some(Spare::Over(h)));
    }
    let u = t - hit;
    let end = hold.with(|p| {
        p.grip = v(0.36, 1.20, 0.30);
        p.shaft = v(0.85, 0.35, 0.40).normalize();
        p.club_face = v(0.42, 0.0, -0.90);
        p.chest = v(22.0, 0.0, 0.0);
        p.root_yaw = 46.0;
        p.look = v(0.3, 0.05, 1.0);
        p.face = face(&[(SMILE, 1.0), (0, 1.0)]);
    });
    let p = play(&[(0.0, strike), (0.12, end), (9.0, end)], u);
    // Off it goes, down the hole.
    (p, Some(Spare::At(met + v(15.0 * u, 7.0 * u - 4.9 * u * u, 0.0))))
}

/// Pats the ball on the turf with the wedge like a basketball, then bats it away with one hand.
pub fn dribble(t: f32) -> (Pose, Option<super::act::Spare>) {
    use super::act::Spare;
    let spot = v(0.34, 0.0, 0.92);
    let hold = |lift: f32| {
        hold_club().with(|p| {
            p.grip = v(0.02, 0.98 + 0.5 * lift, 0.34);
            p.shaft = v(0.42, -0.58 + 0.75 * lift, 0.72).normalize();
            p.club_face = v(0.1, -1.0, 0.2);
            p.hands[1] = hip_hand(1);
            p.hands[1].at += v(-0.10, 0.0, -0.05);
            p.hips = v(-0.05, -0.05, 0.0);
            p.hip = v(6.0, 6.0, -7.0);
            p.chest = v(4.0, 10.0, 4.0);
            p.feet[0] = Foot { at: v(0.14, 0.0, 0.14), yaw: 22.0, heel: 6.0 };
            p.look = v(0.30, -0.45 + 0.8 * lift, 0.85);
            p.face = face(&[(SMIRK, 0.7), (SMILE, 0.4)]);
        })
    };
    const PAT: f32 = 0.40;
    let (first, last) = (0.45, 0.45 + 5.0 * PAT);
    let radius = 0.022;
    if t < first {
        let k = smooth(t / first);
        return (
            hold_club().mix(&hold(0.0), k),
            Some(Spare::At(spot.with_y(radius + 0.40 * (1.0 - (t / first).powi(2)).max(0.0)))),
        );
    }
    if t < last {
        // Up from the turf, met by the club at the top, and down again.
        let u = ((t - first) / PAT).fract();
        let h = 1.0 - (2.0 * u - 1.0).powi(2);
        return (hold(0.10 * h), Some(Spare::At(spot.with_y(radius + 0.36 * h))));
    }
    // One harder bounce, and off it goes.
    let u = t - last;
    let hit = 0.62;
    if u < hit {
        let h = 4.9 * u * (0.94 - u);
        let back = hold(0.0).with(|p| {
            p.grip = v(-0.04, 1.14, 0.50);
            p.shaft = v(-0.72, 0.30, 0.45).normalize();
            p.club_face = v(0.6, 0.0, 0.8);
            p.chest.x = -22.0;
            p.look = v(0.45, 0.10, 0.9);
        });
        return (hold(0.0).mix(&back, smooth(u / 0.45)), Some(Spare::At(spot.with_y(radius + h))));
    }
    let w = u - hit;
    let end = hold(0.0).with(|p| {
        p.grip = v(0.36, 1.22, 0.30);
        p.shaft = v(0.85, 0.32, 0.20).normalize();
        p.chest = v(24.0, 0.0, 0.0);
        p.look = v(0.0, 0.05, 1.0);
        p.face = face(&[(SMILE, 1.0), (0, 1.0)]);
    });
    let y = radius + 4.9 * hit * (0.94 - hit);
    (hold(0.0).mix(&end, smooth(w / 0.12)), Some(Spare::At(v(spot.x + 16.0 * w, y + 6.0 * w - 4.9 * w * w, spot.z))))
}

/// Signs a ball and throws it over her shoulder to the people behind her.
pub fn autograph(t: f32) -> (Pose, Option<super::act::Spare>) {
    use super::act::Spare;
    let base = cover(1.0);
    let ball = v(0.04, 1.26, 0.40);
    let sign = |k: f32| {
        base.with(|p| {
            p.grip = v(0.30, 1.05, 0.12);
            p.hands[1] = Hand {
                at: ball + v(-0.05 + 0.015 * k, 0.03 + 0.010 * (k * 2.0).cos(), 0.0),
                palm: v(0.8, -0.3, 0.0),
                fingers: v(0.5, 0.1, 0.4),
                curl: 0.75,
                elbow: v(-1.0, 0.0, 0.5),
                ..default()
            };
            p.chest = v(0.0, 8.0, 3.0);
            p.look = v(0.05, -0.45, 0.9);
            p.tilt = 6.0;
            p.face = face(&[(SMIRK, 0.6), (BROWS, 0.3)]);
        })
    };
    let kiss = sign(0.0).with(|p| {
        p.hands[1] =
            Hand { at: v(-0.04, 1.49, 0.29), palm: v(0.1, 0.3, -1.0), fingers: v(0.4, 0.9, 0.0), curl: 0.6, ..default() };
        p.look = v(0.0, 0.0, 1.0);
        p.face = face(&[(SMIRK, 0.3), (0, 0.7), (1, 0.7)]);
    });
    // Out past the shoulder, the elbow first, and up from there.
    let out = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.44, 1.52, 0.24), palm: v(0.3, 0.2, -1.0), fingers: v(0.1, 1.0, 0.0), curl: 0.6, ..default() };
        p.chest = v(-6.0, 0.0, 2.0);
        p.look = v(0.05, 0.0, 1.0);
        p.face = face(&[(SMILE, 0.6), (0, 0.8), (1, 0.4)]);
    });
    let toss = base.with(|p| {
        p.hands[1] = open(v(-0.42, 1.78, -0.10), v(0.0, 0.3, -1.0), v(-0.1, 1.0, -0.3));
        p.chest = v(-10.0, -8.0, 3.0);
        p.look = v(0.12, 0.05, 1.0);
        p.face = face(&[(SMILE, 1.0), (0, 1.0)]);
    });
    let done = base.with(|p| p.face = face(&[(SMILE, 1.0)]));
    let mut keys = vec![(0.0, hold_club()), (0.35, sign(0.0))];
    for i in 1..8 {
        keys.push((0.35 + 0.10 * i as f32, sign(i as f32 % 2.0 * 2.0 - 1.0)));
    }
    let away = 1.68;
    keys.extend([(1.30, kiss), (1.42, kiss), (1.58, out), (away, toss), (2.2, toss), (2.7, done), (9.0, done)]);
    let p = play(&keys, t);
    // The body comes a little behind the pose it is told.
    let gone = t - away - 1.0 / 14.0;
    (p, if gone < 0.0 { Some(Spare::Held) } else { (gone < 1.2).then_some(Spare::Tossed(gone)) })
}
