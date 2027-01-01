// SPDX-License-Identifier: Apache-2.0
//! The baritone: a slow, grand swing with a pause at the top and a bow at the end,
//! one long note when it goes well, and a death on stage when it does not.

use super::{
    moves::*,
    rig::{Hand, Pose, play},
};
use crate::play::Feeling;
use bevy::prelude::*;
use fairwhirl_core::Club;
use std::f32::consts::{PI, TAU};

const SING: [(usize, f32); 3] = [(JAW, 1.0), (BROWS, 0.8), (SURPRISE, 0.25)];

/// The club out to the side like a stick held for the gallery, clear of a wide waistcoat.
fn present(p: &mut Pose) {
    p.grip = v(0.44, 1.02, 0.20);
    p.shaft = v(0.62, 0.72, 0.22).normalize();
    *p = super::style_b::eased(
        *p,
        [0.017, 0.009, 0.033, 0.015, 0.010, 0.055, -0.198, -0.096, 0.184, -0.115, -0.112, 0.226],
        [0.0; 13],
    );
}

/// The same on a small stage, with the page beside him.
pub fn indoors(mut p: Pose) -> Pose {
    let less = |x: f32, from: f32| if x > from { from + (x - from) * 0.2 } else { x };
    p.hips.y -= 0.05;
    p.hands[1].at.y = less(p.hands[1].at.y, 1.54);
    p.hands[1].at.x = -less(-p.hands[1].at.x, 0.31);
    p.hands[1].fingers.x = -less(-p.hands[1].fingers.x, 0.35);
    p.grip.x = less(p.grip.x, 0.38);
    p.grip.y = less(p.grip.y, 1.02);
    p.shaft.x = less(p.shaft.x, 0.16);
    p.shaft = p.shaft.normalize_or(Vec3::NEG_Y);
    super::style_b::eased(p, [-0.001, 0.0, -0.001, 0.027, 0.200, 0.084, 0.0, 0.0, 0.0, 0.148, 0.028, 0.092], [0.0; 13])
}

fn on_heart() -> Hand {
    Hand {
        at: v(-0.02, 1.27, 0.245),
        palm: v(0.1, 0.0, -1.0),
        fingers: v(0.85, 0.50, 0.0),
        curl: 0.15,
        elbow: v(-0.9, -0.1, 0.1),
        ..default()
    }
}

fn wide(up: f32) -> Hand {
    Hand {
        at: v(-0.78, 1.46 + 0.18 * up, 0.12),
        palm: v(0.25, 0.45, 0.85),
        fingers: v(-0.92, 0.36, 0.12),
        curl: 0.08,
        ..default()
    }
}

// The swing.

pub fn address(st: &Stance, p: &mut Pose) {
    if st.club == Club::Putter {
        // He bends from the ribs: the waistcoat is in the way.
        p.hip.y -= 6.0;
        return;
    }
    // Room for the waistcoat, chin high.
    p.hips.z -= 0.02;
    p.feet[0].yaw += 3.0;
}

/// Rises for the whole of the way back, then stands and lets them wonder.
pub fn back(pull: f32, key: impl Fn(usize) -> Pose) -> Pose {
    // The arm is long from the first moment.
    let away = key(1).mix(&key(2), 0.20).with(|p| p.taut = 1.0);
    let keys = [
        (0.0, key(1)),
        (0.035, away),
        (0.26, key(2)),
        (0.55, key(3)),
        (0.86, key(4)),
        (1.0, held(&key(4), 1.0)),
        (1.1, held(&key(4), 1.0)),
    ];
    play(&keys, pull)
}

/// A breath at the top: taller, eyes closed.
pub fn held(top: &Pose, k: f32) -> Pose {
    top.with(|p| {
        p.hips.y += 0.012 * k;
        p.chest.y -= 3.0 * k;
        p.grip.y += 0.015 * k;
        p.face = face(&[(0, 0.9 * k), (1, 0.9 * k), (BROWS, 0.7 * k), (SMILE, 0.3 * k)]);
    })
}

/// A finish for the back row, and then a bow to it.
pub fn through(t: f32, power: f32, key: impl Fn(usize) -> Pose) -> Pose {
    let p = power.clamp(0.25, 1.0);
    let round = ((p - 0.40) / 0.40).clamp(0.0, 1.0);
    let slow = 1.35 - 0.25 * p;
    let part = |k: f32| (round * 2.0 - k).clamp(0.0, 1.0);
    let short = key(9).mix(&key(8), 0.35 * (1.0 - round)).mix(&key(10), part(0.0));
    let end = short.mix(&key(11), part(1.0)).with(|q| {
        q.look = v(0.98, 0.20, 0.10);
        q.face = face(&[(BROWS, 0.9), (SMILE, 0.5)]);
    });
    let stand = hold_club().with(|q| {
        present(q);
        q.root_yaw = 60.0;
        q.look = v(0.4, 0.15, 0.9);
        q.hands[1] = wide(0.0);
        q.face = face(&[(SMILE, 0.8), (BROWS, 0.6)]);
    });
    let easy = wait(0.0).with(|q| {
        q.root_yaw = 60.0;
        q.look = v(0.5, 0.12, 0.85);
    });
    let low = bow(&stand, 1.0);
    play(
        &[
            (0.0, key(7)),
            (0.075 * slow, key(7).mix(&key(8), 0.55 + 0.45 * p)),
            (0.20 * slow, key(8).mix(&key(9), 0.35 + 0.65 * p)),
            (0.36 * slow, short),
            (0.56 * slow, end),
            (1.7, end),
            (2.5, stand),
            (2.7, stand),
            (3.3, low),
            (3.8, low),
            (4.5, stand),
            (5.3, easy),
        ],
        t,
    )
}

/// Bends from the hips, one hand over the waistcoat, the club still held out.
fn bow(from: &Pose, k: f32) -> Pose {
    super::style_b::eased(
        from.with(|p| {
            p.hip.y += 34.0 * k;
            p.chest.y += 26.0 * k;
            p.hips.z -= 0.16 * k;
            p.hips.y -= 0.03 * k;
            p.grip = v(0.58, 0.96, 0.12);
            p.shaft = v(0.80, 0.55, -0.10).normalize();
            p.hands[1] = Hand {
                at: v(-0.04, 0.98, 0.50),
                palm: v(0.0, 0.2, -1.0),
                fingers: v(0.95, 0.1, 0.0),
                curl: 0.15,
                elbow: v(-0.9, 0.1, 0.0),
                ..default()
            };
            p.look = v(0.0, -0.45, 1.0);
            p.face = face(&[(SMILE, 0.6), (0, 0.8), (1, 0.8)]);
        }),
        [0.014, 0.004, -0.012, 0.054, -0.003, 0.036, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [-0.002, -0.020, -0.017, -0.005, -0.005, 0.0, -0.018, 0.063, 0.039, 0.032, 0.026, 0.007, -0.067],
    )
}

// Between shots.

pub fn carriage(p: &mut Pose) {
    p.chest.y -= 5.0;
    p.look.y += 0.05;
    p.feet[0].yaw += 8.0;
    p.feet[1].yaw -= 8.0;
}

/// Hums, and one hand leads an orchestra only he can hear.
pub fn wait(t: f32) -> Pose {
    let beat = t * 1.9;
    let swell = 0.5 + 0.5 * (t * 0.7).sin();
    super::style_b::eased(
        hold_club().with(|p| {
            p.grip = v(0.38, 0.97, 0.20);
            p.shaft = v(0.32, -0.80, 0.42);
            p.hands[1] = Hand {
                at: v(-0.30 - 0.06 * beat.sin(), 1.20 + 0.055 * (beat * 2.0).sin() + 0.05 * swell, 0.32),
                palm: v(0.35, -0.85, 0.2),
                fingers: v(0.15, 0.35 + 0.25 * (beat * 2.0).cos(), 1.0),
                curl: 0.30,
                ..default()
            };
            p.chest = v(4.0 * (t * 0.35).sin(), -4.0 - 2.0 * swell, 1.5 * beat.sin());
            p.hips.x = 0.018 * (t * 0.95).sin();
            p.tilt = 3.0 * beat.sin();
            p.look = v(0.22 * (t * 0.31).sin(), 0.08, 1.0);
            p.face = face(&[(SMILE, 0.45), (BROWS, 0.3 + 0.3 * swell), (0, 0.55 * swell), (1, 0.55 * swell)]);
        }),
        [0.007, -0.009, -0.008, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.001, 0.0, 0.0],
        [0.0; 13],
    )
}

pub fn portrait() -> [f32; 11] {
    face(&[(SMILE, 0.7), (BROWS, 0.6)])
}

/// Before the first shot of a hole: a cough, and the scarf where it belongs.
pub fn warm_up(t: f32) -> Pose {
    let base = wait(0.0);
    let cough = |k: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.05, 1.50, 0.30),
                palm: v(0.3, -0.2, -1.0),
                fingers: v(0.6, 0.8, 0.0),
                curl: 0.85,
                elbow: v(-0.8, 0.0, 0.0),
                ..default()
            };
            p.chest.y += 6.0 * k;
            p.look = v(0.1, -0.15 * k, 1.0);
            p.face = face(&[(JAW, 0.3 * k), (0, 0.6), (1, 0.6), (BROWS, 0.4)]);
        })
    };
    let tall = base.with(|p| {
        p.hands[1] = on_heart();
        p.chest.y = -10.0;
        p.look = v(-0.2, 0.25, 1.0);
        p.face = face(&[(BROWS, 0.8), (SMILE, 0.3)]);
    });
    play(
        &[
            (0.0, base),
            (0.4, cough(0.0)),
            (0.55, cough(1.0)),
            (0.7, cough(0.0)),
            (0.85, cough(1.0)),
            (1.0, cough(0.0)),
            (1.5, tall),
            (2.1, tall),
            (2.6, base),
        ],
        t,
    )
}

// What he does after a shot.

/// When the note begins.
pub const NOTE: f32 = 0.55;

/// One note, with everything he has.
fn note(t: f32, long: f32) -> Pose {
    let base = wait(0.0).with(|p| p.face = face(&[(SMILE, 0.6), (BROWS, 0.5)]));
    let breath = base.with(|p| {
        p.hands[1] = on_heart();
        present(p);
        p.chest.y = 5.0;
        p.hips.y = -0.05;
        p.look = v(0.0, -0.05, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (BROWS, 0.6)]);
    });
    let sing = |s: f32, open: f32| {
        base.with(|p| {
            let shake = (s * 34.0).sin();
            p.grip = v(0.64, 1.44 + 0.10 * open, 0.14);
            p.shaft = v(0.80, 0.58, 0.05).normalize();
            p.hands[1] = wide(open);
            p.hands[1].at.y += 0.006 * shake;
            p.chest = v(0.0, -14.0 - 4.0 * open, 0.8 * shake);
            p.hip.y = 0.0;
            p.hips.y = 0.012 * open;
            p.feet[0].heel = 16.0 * open;
            p.feet[1].heel = 16.0 * open;
            p.look = v(0.12 * (s * 1.4).sin(), 0.38, 1.0);
            p.tilt = 1.2 * shake;
            p.face = face(&SING);
            p.face[0] = 0.85;
            p.face[1] = 0.85;
        })
    };
    let end = NOTE + long;
    if t < end && t > NOTE + 0.3 {
        return sing(t, smooth((t - NOTE - 0.3) / (long - 0.3)));
    }
    let thanks = base.with(|p| {
        present(p);
        p.hands[1] = on_heart();
        p.look = v(0.0, 0.05, 1.0);
        p.face = face(&[(LAUGH, 0.8), (BROWS, 0.7)]);
    });
    if t <= NOTE + 0.3 {
        return play(&[(0.0, base), (0.38, breath), (NOTE - 0.05, breath), (NOTE + 0.3, sing(NOTE + 0.3, 0.0))], t);
    }
    play(
        &[(0.0, sing(end, 1.0)), (0.5, thanks), (1.0, thanks), (1.5, bow(&thanks, 0.7)), (1.9, bow(&thanks, 0.7)), (2.5, thanks)],
        t - end,
    )
}

/// Kisses for the stalls, the circle and the ball.
fn kisses(t: f32, n: usize) -> Pose {
    let base = wait(0.0).with(|p| {
        present(p);
        p.face = face(&[(SMILE, 0.9), (BROWS, 0.5)]);
    });
    let lips = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.05, 1.50, 0.33),
            palm: v(0.2, 0.1, -1.0),
            fingers: v(0.35, 0.95, 0.0),
            curl: 0.45,
            elbow: v(-0.8, 0.0, 0.0),
            ..default()
        };
        p.face = face(&[(0, 0.9), (1, 0.9), (SURPRISE, 0.35), (BROWS, 0.6)]);
    });
    let away = |x: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.42 + 0.12 * x, 1.52, 0.48),
                palm: v(0.1, 0.55, 0.8),
                fingers: v(-0.35 + 0.4 * x, 0.6, 0.6),
                curl: 0.05,
                ..default()
            };
            p.look = v(0.45 * x - 0.15, 0.12, 1.0);
            p.chest.x = 16.0 * x - 5.0;
            p.face = face(&[(LAUGH, 0.8), (BROWS, 0.8)]);
        })
    };
    let mut keys = vec![(0.0, base)];
    for i in 0..n {
        let at = 0.40 + i as f32 * 0.95;
        keys.extend([
            (at, lips),
            (at + 0.15, lips),
            (at + 0.45, away([-0.8, 0.9, 0.0][i % 3])),
            (at + 0.62, away([-0.8, 0.9, 0.0][i % 3])),
        ]);
    }
    let last = keys[keys.len() - 1].0;
    keys.extend([(last + 0.7, base), (last + 9.0, base)]);
    play(&keys, t)
}

/// The whole house stands: the longest note, bows to both sides, and a hand on his heart.
fn curtain_call(t: f32) -> Pose {
    const LONG: f32 = 1.9;
    let done = NOTE + LONG + 1.0;
    if t < done {
        return note(t, LONG);
    }
    let base = note(done, LONG);
    let to = |x: f32| {
        bow(&base, 1.0).with(|p| {
            p.chest.x = 24.0 * x;
            p.hip.x = 14.0 * x;
        })
    };
    let u = t - done;
    if u < 2.5 {
        return play(
            &[(0.0, base), (0.45, to(1.0)), (0.75, to(1.0)), (1.2, base), (1.65, to(-1.0)), (1.95, to(-1.0)), (2.5, base)],
            u,
        );
    }
    // Then he only looks round the house, with his hand on his heart.
    let round = smooth((u - 2.5) / 0.6) * ((u - 2.5) * 0.9).sin();
    base.with(|p| {
        p.look.x += 0.45 * round;
        p.tilt += 4.0 * round;
    })
}

/// Conducts the last bar and closes it with finger and thumb.
fn last_bar(t: f32) -> Pose {
    let base = wait(0.0);
    let lead = |x: f32, y: f32, c: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.30 + x, 1.42 + y, 0.36),
                palm: v(0.4, -0.7, 0.4),
                fingers: v(0.1, 0.6, 0.8),
                curl: c,
                ..default()
            };
            p.chest.x = 40.0 * x;
            p.look = v(x, 0.10 + y * 0.3, 1.0);
            p.tilt = 30.0 * x;
            p.face = face(&[(SMILE, 0.5), (BROWS, 0.6), (0, 0.7), (1, 0.7)]);
        })
    };
    play(
        &[
            (0.0, base),
            (0.35, lead(-0.12, 0.10, 0.2)),
            (0.70, lead(0.08, -0.06, 0.2)),
            (1.05, lead(-0.14, 0.14, 0.2)),
            (1.40, lead(0.0, 0.05, 0.3)),
            (1.62, lead(0.02, 0.09, 0.85)),
            (2.0, lead(0.02, 0.09, 0.85)),
            (2.6, base),
            (9.0, base),
        ],
        t,
    )
}

/// The back of a hand to the brow. Nobody has ever suffered so.
fn anguish(t: f32) -> Pose {
    let base = wait(0.0).with(|p| p.face = face(&[(SAD, 0.5), (BROWS, 0.5)]));
    let brow = |s: f32| {
        base.with(|p| {
            present(p);
            p.hands[1] = Hand {
                at: v(-0.05, 1.71, 0.25),
                palm: v(0.0, 0.3, 1.0),
                fingers: v(0.9, 0.35, 0.1),
                curl: 0.2,
                elbow: v(-0.8, 0.5, 0.2),
                ..default()
            };
            p.chest = v(-12.0, -14.0, 5.0 + 2.0 * s);
            p.look = v(0.45, 0.35, 0.8);
            p.tilt = 9.0;
            p.hips.x = 0.04;
            p.face = face(&[(SAD, 1.0), (0, 0.9), (1, 0.9), (JAW, 0.25), (BROWS, 0.8)]);
        })
    };
    // Has anybody noticed?
    let peek = brow(0.0).with(|p| {
        p.face = face(&[(SAD, 0.5), (0, 0.9), (BROWS, 0.9)]);
        p.look = v(0.1, 0.10, 1.0);
    });
    play(
        &[
            (0.0, base),
            (0.5, brow(0.0)),
            (1.1, brow(1.0)),
            (1.6, brow(0.0)),
            (1.9, peek),
            (2.4, peek),
            (2.7, brow(1.0)),
            (3.3, brow(0.0)),
            (4.0, base),
            (9.0, base),
        ],
        t,
    )
}

/// When he reaches the boards, and when one eye opens.
pub const FALL: f32 = 2.15;
const PEEK: f32 = 3.2;

/// Dies on stage. Slowly.
fn death(t: f32) -> Pose {
    let base = wait(0.0).with(|p| p.face = face(&[(SURPRISE, 0.6), (JAW, 0.4)]));
    let struck = base.with(|p| {
        present(p);
        p.hands[1] = on_heart();
        p.chest = v(-8.0, -10.0, 6.0);
        p.look = v(0.2, 0.35, 1.0);
        p.face = face(&[(SAD, 0.8), (JAW, 0.8), (BROWS, 1.0)]);
    });
    let stagger = |x: f32| {
        struck.with(|p| {
            p.root = v(x, 0.0, 0.0);
            p.hips.y = -0.09;
            p.chest.z = 90.0 * x;
            p.hip.z = 40.0 * x;
            p.hands[1] =
                Hand { at: v(-0.45, 1.62, 0.35), palm: v(0.3, 0.2, 1.0), fingers: v(-0.3, 0.9, 0.3), curl: 0.2, ..default() };
            p.grip = v(0.56, 1.00, 0.22);
            p.shaft = v(0.84, 0.45, 0.20).normalize();
        })
    };
    let knees = struck.with(|p| {
        p.hips = v(0.0, -0.50, -0.05);
        p.hip.y = -4.0;
        p.chest = v(0.0, -8.0, 0.0);
        for (f, k) in p.feet.iter_mut().zip([1.0, -1.0]) {
            f.at = v(0.17 * k, 0.03, -0.34);
            f.heel = 62.0;
        }
        p.hands[1] = Hand { at: v(-0.10, 1.08, 0.62), palm: v(0.2, 0.5, 0.8), fingers: v(0.0, 0.6, 0.8), curl: 0.2, ..default() };
        p.grip = v(0.52, 0.52, 0.16);
        p.shaft = v(0.95, -0.10, 0.20).normalize();
    });
    let down = |breath: f32| {
        base.with(|p| {
            p.hips = v(0.0, -0.835, -0.05);
            p.hip = v(0.0, -82.0, 0.0);
            p.chest = v(0.0, -84.0 + 2.0 * breath, 0.0);
            p.feet[0].at = v(0.18, 0.0, 0.46);
            p.feet[1].at = v(-0.24, 0.0, 0.62);
            p.feet[1].yaw = -30.0;
            p.hands[1] = Hand {
                at: v(0.02, 0.44 + 0.012 * breath, -0.34),
                palm: v(0.0, -1.0, 0.0),
                fingers: v(0.9, 0.0, -0.45),
                curl: 0.2,
                elbow: v(-0.9, 0.2, 0.0),
                ..default()
            };
            p.grip = v(0.62, 0.09, -0.34);
            p.shaft = v(0.98, 0.03, 0.18).normalize();
            p.club_face = Vec3::Y;
            p.look = v(0.10, 1.0, 0.0);
            p.tilt = 6.0;
            p.face = face(&[(0, 1.0), (1, 1.0), (JAW, 0.5), (SAD, 0.3)]);
        })
    };
    let eye = down(0.0).with(|p| {
        p.look = v(0.45, 0.8, 0.45);
        p.face = face(&[(0, 1.0), (BROWS, 0.7), (SMIRK, 0.5)]);
    });
    if t > PEEK + 0.9 {
        return play(&[(0.0, eye), (0.15, down(0.0)), (0.9, down(1.0)), (1.8, down(0.0)), (9.0, down(0.0))], t - PEEK - 0.9);
    }
    play(
        &[
            (0.0, base),
            (0.30, struck),
            (0.60, struck),
            (0.90, stagger(0.12)),
            (1.20, stagger(-0.10)),
            (1.55, knees),
            (1.80, knees),
            (FALL, down(0.0)),
            (2.6, down(1.0)),
            (PEEK, down(0.0)),
            (PEEK + 0.12, eye),
            (PEEK + 0.9, eye),
        ],
        t,
    )
}

pub fn feel(f: Feeling, t: f32) -> Pose {
    use Feeling::*;
    match f {
        Record => curtain_call(t),
        Thrilled => note(t, 1.7),
        Pleased => kisses(t, 2),
        Calm => last_bar(t),
        Cross => anguish(t),
        Furious => death(t),
    }
}

/// Sweeps in with his back to the house, turns with open arms, bows and holds a last short note.
pub fn enter(t: f32) -> Pose {
    let base = super::style_b::eased(
        hold_club().with(|p| {
            p.grip = v(0.62, 1.40, 0.14);
            p.shaft = v(0.80, 0.58, 0.05).normalize();
            p.hands[1] = wide(0.6);
            p.chest.y = -10.0;
            p.look = v(0.0, 0.20, 1.0);
            p.face = face(&[(BROWS, 0.8), (SMILE, 0.8)]);
        }),
        [-0.001, -0.001, 0.003, -0.296, 0.011, 0.077, 0.027, -0.012, -0.044, 0.002, 0.005, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.036, 0.025, -0.061, 0.0],
    );
    let turn = smooth(t / 0.75);
    let step = (turn * TAU).sin();
    let front = base.with(|p| {
        p.root = v(-0.75 * (1.0 - turn), 0.02 * (turn * PI).sin(), 0.0);
        p.root_yaw = -200.0 * (1.0 - turn);
        p.feet[0].at.y = 0.05 * step.max(0.0);
        p.feet[1].at.y = 0.05 * (-step).max(0.0);
    });
    if t < 0.75 {
        return front;
    }
    let sing = base.with(|p| {
        p.chest.y = -15.0;
        p.look = v(0.0, 0.32, 1.0);
        p.feet[0].heel = 12.0;
        p.feet[1].heel = 12.0;
        p.face = face(&SING);
    });
    play(&[(0.0, base), (0.45, bow(&base, 1.0)), (0.70, bow(&base, 1.0)), (1.10, sing), (1.45, sing), (1.65, base)], t - 0.75)
}

/// A music stand with the score of the hole on it.
pub fn stand_of_music(e: &mut EntityCommands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let mut paint = |c: u32, rough: f32, metal: f32| {
        mats.add(StandardMaterial {
            base_color: crate::ui::kit::hue(c),
            perceptual_roughness: rough,
            metallic: metal,
            ..default()
        })
    };
    let (brass, wood, paper, ink) =
        (paint(0xD9AA4E, 0.3, 0.85), paint(0x5A2E22, 0.6, 0.0), paint(0xFBF4E2, 0.9, 0.0), paint(0x2A2230, 0.8, 0.0));
    let pole = meshes.add(Cylinder::new(0.013, 0.98));
    let leg = meshes.add(Capsule3d::new(0.011, 0.34));
    let (desk, lip, sheet) = (
        meshes.add(Cuboid::new(0.50, 0.34, 0.016)),
        meshes.add(Cuboid::new(0.50, 0.018, 0.055)),
        meshes.add(Cuboid::new(0.205, 0.285, 0.004)),
    );
    let (staff, note) = (meshes.add(Cuboid::new(0.165, 0.0016, 0.001)), meshes.add(Sphere::new(0.0055)));
    e.with_children(|p| {
        p.spawn((Mesh3d(pole), MeshMaterial3d(brass.clone()), Transform::from_xyz(0.0, 0.58, 0.0)));
        for i in 0..3 {
            let q = Quat::from_rotation_y(i as f32 * TAU / 3.0);
            let at = q * v(0.0, 0.10, 0.14);
            p.spawn((
                Mesh3d(leg.clone()),
                MeshMaterial3d(brass.clone()),
                Transform::from_translation(at).with_rotation(q * Quat::from_rotation_x(2.15)),
            ));
        }
        let tilt = Quat::from_rotation_x(-0.42);
        p.spawn((Transform::from_xyz(0.0, 1.14, 0.0).with_rotation(tilt), Visibility::default())).with_children(|p| {
            p.spawn((Mesh3d(desk), MeshMaterial3d(wood.clone()), Transform::default()));
            p.spawn((Mesh3d(lip), MeshMaterial3d(wood), Transform::from_xyz(0.0, -0.165, 0.028)));
            for side in [-1.0, 1.0] {
                p.spawn((Mesh3d(sheet.clone()), MeshMaterial3d(paper.clone()), Transform::from_xyz(0.107 * side, -0.004, 0.012)));
                for row in 0..4 {
                    let y = 0.100 - row as f32 * 0.066;
                    for l in 0..5 {
                        let at = v(0.107 * side, y - l as f32 * 0.0075, 0.0145);
                        p.spawn((Mesh3d(staff.clone()), MeshMaterial3d(ink.clone()), Transform::from_translation(at)));
                    }
                    for n in 0..5 {
                        let up = ((n * 3 + row * 2) % 5) as f32 * 0.0075;
                        let at = v(0.107 * side - 0.066 + n as f32 * 0.033, y - up, 0.0148);
                        p.spawn((Mesh3d(note.clone()), MeshMaterial3d(ink.clone()), Transform::from_translation(at)));
                    }
                }
            }
        });
    });
}
