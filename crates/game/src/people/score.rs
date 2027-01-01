// SPDX-License-Identifier: Apache-2.0
//! Moves written as data: keys for the body, steps for the feet. What every move needs is done here for all of them: it
//! begins where somebody stands, the eyes lead, arms and club come after the body, and a foot stands until its next step.

use super::{
    moves::*,
    rig::{Foot, Hand, Pose, euler, play},
};
use crate::play::Feeling;
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use std::{f32::consts::PI, sync::LazyLock};

/// How a body comes to a key from the one before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// Through it, on to the next.
    Flow,
    /// Fast at first, then it comes to rest.
    Out,
    /// Gathers speed and arrives with all of it, as in a blow.
    In,
    /// Past it by this part of the way, and back.
    Over(f32),
}

impl Pace {
    fn of(self, u: f32) -> f32 {
        match self {
            Pace::Flow => u,
            Pace::Out => 1.0 - (1.0 - u).powf(2.4),
            Pace::In => u.powf(2.0),
            Pace::Over(by) => {
                let (c, w) = (0.7 + by * 10.0, u - 1.0);
                1.0 + (c + 1.0) * w.powi(3) + c * w * w
            }
        }
    }
}

/// Where the body is at a moment. Its feet only say how far the heels are up.
pub struct Key {
    at: f32,
    pace: Pace,
    pose: Pose,
}

/// A foot goes to another place, seen from where the move began. Off the ground it waits there for
/// its next step.
pub struct Step {
    foot: usize,
    at: f32,
    long: f32,
    to: Vec3,
    yaw: f32,
    /// Metres it is lifted on the way.
    high: f32,
}

/// One move.
pub struct Score {
    pub long: f32,
    /// Where they look for most of it, degrees from the way of a golfer at the ball.
    faces: f32,
    /// Seconds in which somebody turns there.
    turns: (f32, f32),
    keys: Vec<Key>,
    steps: Vec<Step>,
}

/// Seconds after the hips: the eyes, the face, the chest, the head, the arms and the club.
const EYES: f32 = -0.07;
const FACE: f32 = -0.03;
const CHEST: f32 = 0.03;
const HEAD: f32 = 0.05;
const ARMS: f32 = 0.05;
const CLUB: f32 = 0.07;

/// Degrees from the way of a golfer at the ball to the camera that shows them after a shot.
pub const CAMERA: f32 = 38.0;

impl Score {
    fn key(&self, t: f32) -> Pose {
        let i = self.keys.partition_point(|k| k.at <= t);
        let near: Vec<_> = self.keys[i.saturating_sub(2)..(i + 2).min(self.keys.len())].iter().map(|k| (k.at, k.pose)).collect();
        let (Some(a), Some(b)) = (i.checked_sub(1).map(|i| &self.keys[i]), self.keys.get(i)) else { return play(&near, t) };
        let u = b.pace.of((t - a.at) / (b.at - a.at));
        play(&near, a.at + (b.at - a.at) * u).with(|p| {
            // Hands turn round from one key to the next. Blended straight across they would flip over half way.
            for (h, (a, b)) in p.hands.iter_mut().zip(a.pose.hands.iter().zip(&b.pose.hands)) {
                (h.fingers, h.palm) = a.turned(b, smooth(u));
            }
        })
    }

    /// The body with everything that comes after the hips.
    fn body(&self, t: f32) -> Pose {
        let [chest, head, arms, club] = [CHEST, HEAD, ARMS, CLUB].map(|late| self.key(t - late));
        self.key(t).with(|p| {
            (p.chest, p.tilt) = (chest.chest, head.tilt);
            (p.look, p.face) = (self.key(t - EYES).look, self.key(t - FACE).face);
            (p.hands, p.grip) = (arms.hands, arms.grip);
            (p.shaft, p.club_face) = (club.shaft, club.club_face);
        })
    }

    /// The pose `t` seconds after it began, and how fast to follow it. `from` is how they stood then.
    pub fn at(&self, style: SwingStyle, t: f32, from: &Pose) -> (Pose, f32) {
        let round = |deg: f32| Quat::from_rotation_y(deg.to_radians());
        let mut p = self.body(t);
        manner(style, &mut p);
        super::style_b::greets(style, &mut p);
        let start = from.root.with_y(0.0);
        let turned = smooth((t - self.turns.0) / (self.turns.1 - self.turns.0));
        p.root = start + round(self.faces) * p.root;
        p.root_yaw = from.root_yaw + (self.faces + p.root_yaw - from.root_yaw) * turned;
        for s in 0..2 {
            let (at, yaw, heel) = self.foot(s, t, from);
            let own = p.feet[s].heel;
            p.feet[s] = Foot { at: round(-p.root_yaw) * (at - p.root), yaw: yaw - p.root_yaw, heel: heel + own };
        }
        // A club that lies over the shoulder comes down more slowly.
        let soon = if style == SwingStyle::SlapShot { 0.45 } else { 0.88 };
        (p, 1.5 + 32.0 * smooth(t / soon))
    }

    /// Where a foot is, not counted from the body: place, turn, and how far the heel is up.
    fn foot(&self, s: usize, t: f32, from: &Pose) -> (Vec3, f32, f32) {
        let round = |deg: f32| Quat::from_rotation_y(deg.to_radians());
        let start = from.root.with_y(0.0);
        let mut at = (from.root + round(from.root_yaw) * from.feet[s].at).with_y(0.0);
        let mut yaw = from.root_yaw + from.feet[s].yaw;
        let mut heel = from.feet[s].heel * (1.0 - smooth(t / 0.4));
        for step in self.steps.iter().filter(|x| x.foot == s && x.at < t) {
            let u = ((t - step.at) / step.long).min(1.0);
            let k = smooth(u);
            at = at.lerp(start + round(self.faces) * step.to, k) + Vec3::Y * step.high * (u * PI).sin();
            yaw += (self.faces + step.yaw - yaw) * k;
            // The toes hang while it is in the air.
            heel = heel * (1.0 - k) + 26.0 * smooth(step.to.y / 0.2) * k + 150.0 * step.high.min(0.2) * (u * PI).sin();
        }
        (at, yaw, heel)
    }
}

/// Hands and club as the pose has them for an upright body, carried along by its chest.
pub(super) fn carried(mut p: Pose) -> Pose {
    let hub = p.hips + Vec3::Y * WAIST;
    let q = euler(p.chest);
    let at = |x: Vec3| hub + q * (x - Vec3::Y * WAIST);
    for h in &mut p.hands {
        (h.at, h.palm, h.fingers, h.elbow) = (at(h.at), q * h.palm, q * h.fingers, q * h.elbow);
    }
    (p.grip, p.shaft, p.club_face) = (at(p.grip), q * p.shaft, q * p.club_face);
    p
}

/// A pose on the way from one to another, with the hands turned round and not straight across.
fn between(a: &Pose, b: &Pose, k: f32) -> Pose {
    a.mix(b, k).with(|p| {
        for (h, (a, b)) in p.hands.iter_mut().zip(a.hands.iter().zip(&b.hands)) {
            (h.fingers, h.palm) = a.turned(b, k);
        }
    })
}

/// Where a body bends, metres up.
const WAIST: f32 = 1.08;

/// The move for what somebody feels, if it is written this way. `n` picks one of several.
pub fn of(style: SwingStyle, f: Feeling, n: u32) -> Option<&'static Score> {
    match (style, f) {
        (SwingStyle::SlapShot, Feeling::Thrilled) if n % 3 == 2 => Some(&RIFF),
        (SwingStyle::SlapShot, Feeling::Cross) if n % 3 == BOX => Some(&SIN_BIN),
        (SwingStyle::Elegant, Feeling::Thrilled) if n % 3 == 2 => Some(&MIC_DROP),
        (SwingStyle::Elegant, Feeling::Cross) if n % 2 == SLATE => Some(&CUT),
        (SwingStyle::Smooth, Feeling::Thrilled) if n % 2 == 1 => Some(&PROOF),
        (SwingStyle::Smooth, Feeling::Cross) if n % 2 == 1 => Some(&ERROR_BAR),
        _ => None,
    }
}

/// How many ways somebody has to show a feeling.
pub fn ways(style: SwingStyle, f: Feeling) -> u32 {
    match (style, f) {
        (SwingStyle::SlapShot, Feeling::Thrilled | Feeling::Cross) => 3,
        (SwingStyle::SlapShot, Feeling::Furious) => 2,
        (SwingStyle::Elegant, Feeling::Pleased | Feeling::Thrilled) => 3,
        (SwingStyle::Elegant, Feeling::Cross) => 2,
        (SwingStyle::Smooth, Feeling::Thrilled | Feeling::Cross) => 2,
        _ => 1,
    }
}

/// What somebody does after a shot, `t` seconds after it ended, and how fast. `from` is how they stood then.
pub fn feels(style: SwingStyle, f: Feeling, t: f32, n: u32, from: &Pose) -> (Pose, f32) {
    match of(style, f, n) {
        Some(s) => s.at(style, t, from),
        None => (feel(style, f, t, n).with(|p| p.root_yaw += CAMERA), settle(t)),
    }
}

/// The driver is a guitar. Three great windmills, a hop, a leap, and then he sees the people who came for the golf.
static RIFF: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let base = hold_club().with(|p| p.look = v(0.5, 0.12, 0.9));
    let takes = base.with(|p| {
        p.hips.y = 0.01;
        p.chest = v(0.0, -10.0, 0.0);
        p.look = v(0.0, 0.02, 1.0);
        p.face = face(&[(SURPRISE, 0.9), (JAW, 0.55), (BROWS, 1.0)]);
    });
    let grins = takes.with(|p| {
        p.tilt = 9.0;
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.6), (BROWS, 0.8)]);
    });
    let ducks = grins.with(|p| {
        p.hips.y = -0.15;
        p.chest = v(-8.0, 24.0, 0.0);
        p.look = v(0.1, -0.25, 1.0);
        p.grip = v(0.34, 0.84, 0.40);
        p.shaft = v(0.0, -0.45, 0.85);
        p.hands[1] = fist(v(-0.40, 0.86, 0.22), v(0.0, -0.4, 1.0));
    });
    let rock = face(&[(0, 1.0), (1, 1.0), (ANGRY, 0.35), (LAUGH, 0.5), (JAW, 0.35)]);
    // The neck in the lead hand, the body of it before his belly.
    let guitar = base.with(|p| {
        p.root_yaw = -10.0;
        p.grip = v(0.30, 1.20, 0.38);
        p.shaft = v(-0.85, -0.34, 0.14).normalize();
        p.club_face = v(0.0, 0.3, 1.0);
        p.hands[0].elbow = v(1.5, 0.8, 0.3);
        p.face = rock;
    });
    let hand = |at, palm, fingers| Hand { at, palm, fingers, curl: 0.55, ..default() };
    let up = guitar.with(|p| {
        p.hips = v(0.0, -0.07, 0.05);
        p.chest = v(-8.0, -20.0, -5.0);
        p.look = v(0.05, 0.42, 1.0);
        p.hands[1] = hand(v(-0.40, 1.98, 0.22), v(0.8, -0.1, 0.5), v(0.05, 1.0, 0.0));
    });
    let hit = guitar.with(|p| {
        p.hips = v(0.0, -0.16, -0.04);
        p.hip.y = 10.0;
        p.chest = v(6.0, 20.0, 3.0);
        p.look = v(0.0, -0.45, 1.0);
        p.hands[1] = hand(v(-0.05, 1.05, 0.50), v(0.1, 0.0, -1.0), v(0.9, -0.3, 0.1));
    });
    let past = hit.with(|p| {
        p.chest.y = 24.0;
        p.hands[1] = hand(v(-0.44, 0.90, 0.34), v(0.9, 0.0, -0.4), v(-0.2, -0.9, 0.4));
    });
    let round = guitar.with(|p| {
        p.hips = v(0.02, -0.11, 0.0);
        p.chest = v(-2.0, 2.0, -4.0);
        p.look = v(0.0, 0.0, 1.0);
        p.hands[1] = hand(v(-0.80, 1.36, 0.20), v(0.1, -1.0, 0.2), v(-1.0, 0.1, 0.1));
    });
    // The arm stays long on the way down, in front of him.
    let falls = up.with(|p| {
        p.hips = v(0.0, -0.11, 0.01);
        p.chest = v(0.0, -2.0, -1.0);
        p.look = v(0.0, 0.0, 1.0);
        p.hands[1] = hand(v(-0.26, 1.50, 0.62), v(0.4, -0.8, -0.2), v(0.2, 0.3, 1.0));
    });
    const BEAT: f32 = 0.40;
    let beat = |n: f32| 1.16 + BEAT * n;
    let key = |at, pace, pose| Key { at, pace, pose };
    let plays = |at, pace, pose| Key { at, pace, pose: carried(pose) };
    let mut keys = vec![
        key(0.0, Flow, base),
        key(0.14, Over(0.10), takes),
        key(0.34, Flow, grins),
        key(0.52, In, ducks),
        plays(beat(-1.0), Flow, round),
        plays(beat(-0.5), Flow, up),
        plays(beat(-0.24), Flow, falls),
        plays(beat(0.0), Flow, hit),
        plays(beat(0.26), Flow, past),
        plays(beat(0.68), Flow, round),
        plays(beat(1.22), Flow, up),
        plays(beat(1.70), Flow, falls),
        plays(beat(2.0), Flow, hit),
    ];
    // Eighths on one leg.
    let picks = |k: f32, nod: f32| {
        hit.with(|p| {
            p.hips = v(0.07, -0.08 + 0.03 * nod, 0.0);
            p.hip = v(0.0, -4.0, 5.0);
            p.chest = v(4.0, 2.0 + 9.0 * nod, 5.0);
            p.look = v(0.0, 0.05 - 0.35 * nod, 1.0);
            p.grip.y += 0.06;
            p.hands[1].at += v(0.02 * k, 0.13 + 0.07 * k, 0.05);
        })
    };
    for i in 0..4 {
        let n = 2.36 + 0.27 * i as f32;
        keys.extend([plays(beat(n), Flow, picks(1.0, 0.0)), plays(beat(n + 0.13), Flow, picks(-0.6, 1.0))]);
    }
    let low = hit.with(|p| {
        p.hips.y = -0.18;
        p.chest.y = 24.0;
        p.hands[1].at += v(-0.06, 0.12, 0.10);
        p.hands[0].elbow = v(1.3, 0.2, 0.3);
        // Half way already to how it goes up.
        (p.hands[1].palm, p.hands[1].fingers) = (v(0.3, -0.45, -0.75), v(0.70, 0.0, 0.65));
    });
    let air = up.with(|p| {
        p.hips.y = 0.20;
        p.chest = v(-4.0, -8.0, 0.0);
        // Not so high that the picture cuts it.
        p.hands[1].at = v(-0.50, 1.80, 0.28);
        p.face = face(&[(LAUGH, 1.0), (JAW, 0.9), (BROWS, 0.7)]);
    });
    let lands = hit.with(|p| {
        p.hips.y = -0.25;
        p.hands[0].elbow = v(1.3, 0.2, 0.3);
        p.face = rock;
    });
    // One arm to the sky, chin up, and that is the end of the concert.
    let ends = up.with(|p| {
        p.hips = v(0.03, -0.20, 0.03);
        p.chest = v(-12.0, -20.0, -7.0);
        p.look = v(-0.25, 0.75, 0.8);
        // The neck of it goes up.
        p.shaft = v(-0.78, -0.58, 0.16).normalize();
        p.hands[1] = Hand { point: 1.0, ..fist(v(-0.46, 1.72, 0.32), v(-0.25, 1.0, 0.05)) };
        p.face = face(&[(0, 1.0), (1, 1.0), (LAUGH, 1.0), (JAW, 0.7)]);
    });
    let stays = ends.with(|p| {
        p.hips.y -= 0.015;
        p.chest.y -= 2.0;
    });
    // One eye open, the one on the side of the camera.
    let peeks = stays.with(|p| {
        p.look = v(0.10, 0.04, 1.0);
        p.tilt = 9.0;
        p.face = face(&[(1, 1.0), (SURPRISE, 0.5), (SMILE, 0.4), (JAW, 0.15), (BROWS, 1.0)]);
    });
    let caught = base.with(|p| {
        p.hips.y = -0.03;
        p.chest = v(-4.0, -4.0, 0.0);
        p.look = v(-0.75, 0.05, 0.8);
        p.hands[1] = Hand { curl: 0.5, ..hand(v(-0.42, 1.08, 0.26), v(0.6, -0.6, 0.0), v(0.0, 0.2, 1.0)) };
        p.face = face(&[(SURPRISE, 0.55), (BROWS, 1.0), (FROWN, 0.25)]);
    });
    // As if nothing had been: a small cough into the fist.
    let coughs = |k: f32| {
        base.with(|p| {
            p.hips.y = -0.012 * k;
            p.chest = v(-6.0, 9.0 + 9.0 * k, 0.0);
            p.look = v(0.05, -0.26 - 0.10 * k, 1.0);
            p.hands[1] = Hand {
                elbow: v(-0.6, 0.0, 0.0),
                chin: 1.0,
                by: v(-0.012, 0.005, 0.125),
                ..fist(v(-0.03, 1.42, 0.38), v(0.8, 0.5, 0.1))
            };
            p.face = face(&[(SMIRK, 0.5), (0, 0.8), (1, 0.8), (JAW, 0.18 * k)]);
        })
    };
    let done = base.with(|p| {
        p.look = v(0.0, 0.0, 1.0);
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.4)]);
    });
    let hums = |k: f32| {
        done.with(|p| {
            p.chest = v(2.0, 2.0 + 3.0 * k, 0.0);
            p.look = v(-0.15, -0.12 * k, 1.0);
            p.tilt = 5.0 * k;
            p.hands[1] = hand(v(-0.12, 1.08 - 0.07 * k, 0.36), v(0.1, 0.0, -1.0), v(0.9, -0.25, 0.1));
            p.face = face(&[(SMIRK, 1.0), (SMILE, 0.6), (0, 0.7), (1, 0.7)]);
        })
    };
    keys.extend([
        plays(beat(3.55), Flow, low),
        plays(beat(3.82), Flow, falls.with(|p| p.hips.y = 0.05)),
        plays(beat(4.05), Out, air),
        plays(beat(4.32), Flow, air),
        plays(beat(4.67), Flow, falls.with(|p| p.hips.y = 0.02)),
        plays(beat(4.92), Flow, lands),
        plays(
            beat(5.18),
            Flow,
            lands.with(|p| p.hands[1] = hand(v(-0.50, 1.10, 0.46), past.hands[1].palm, past.hands[1].fingers)),
        ),
        plays(beat(5.62), Flow, ends.with(|p| p.hands[1] = round.hands[1])),
        plays(beat(6.12), Out, ends),
        plays(beat(6.82), Flow, stays),
        plays(beat(7.12), Out, peeks),
        plays(beat(7.82), Flow, peeks),
        key(beat(8.42), Flow, caught),
        key(beat(9.02), Flow, caught),
        key(beat(9.60), Out, coughs(0.0)),
        key(beat(9.82), In, coughs(1.0)),
        key(beat(10.02), Flow, coughs(0.1)),
        key(beat(10.24), In, coughs(0.9)),
        key(beat(10.50), Flow, coughs(0.0)),
        // Down in front of him, not past the shoulder.
        key(beat(11.10), Flow, done.with(|p| p.hands[1] = hand(v(-0.32, 1.34, 0.52), v(0.6, -0.6, -0.4), v(0.2, 0.6, 0.7)))),
        key(beat(11.90), Flow, done.with(|p| p.hands[1] = hand(v(-0.44, 1.06, 0.36), v(0.8, -0.5, -0.2), v(0.0, -0.1, 1.0)))),
        // Nobody looks any more. Two fingers play on, for him alone.
        key(beat(13.50), Flow, hums(0.0)),
        key(beat(14.00), Flow, hums(1.0)),
        key(beat(14.50), Flow, hums(0.0)),
        key(beat(15.00), Flow, hums(1.0)),
        key(beat(15.60), Flow, hums(0.1)),
        key(beat(16.70), Flow, hums(0.0)),
        key(beat(17.70), Flow, hums(0.0)),
    ]);
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(1, 0.44, 0.22, v(-0.29, 0.0, 0.0), -22.0, 0.07),
        step(0, 0.60, 0.22, v(0.29, 0.0, 0.10), 22.0, 0.07),
        // The kick, and a hop under it.
        step(1, beat(2.1), 0.18, v(-0.42, 0.09, 0.22), 0.0, 0.02),
        step(0, beat(2.5), 0.15, v(0.20, 0.0, 0.14), 14.0, 0.06),
        step(1, beat(2.5), 0.15, v(-0.50, 0.15, 0.30), 0.0, 0.0),
        step(1, beat(2.88), 0.11, v(-0.40, 0.09, 0.20), 0.0, 0.0),
        step(0, beat(3.02), 0.15, v(0.24, 0.0, 0.12), 16.0, 0.06),
        step(1, beat(3.25), 0.16, v(-0.29, 0.0, 0.02), -18.0, 0.02),
        // The leap.
        step(0, beat(3.75), 0.41, v(0.42, 0.0, 0.10), 26.0, 0.30),
        step(1, beat(3.75), 0.41, v(-0.42, 0.0, 0.02), -26.0, 0.30),
        step(1, beat(7.97), 0.24, v(-0.17, 0.0, 0.08), -14.0, 0.05),
        step(0, beat(8.47), 0.24, v(0.17, 0.0, 0.10), 14.0, 0.05),
    ];
    Score { long: beat(10.7), faces: CAMERA, turns: (0.30, 0.80), keys, steps }
});

/// The way of being cross in which he sends himself off.
pub const BOX: u32 = 2;
/// Seconds in which he sits out his two minutes, and what is heard in the box.
pub const SITS: (f32, f32) = (2.80, 4.62);
pub const BOXED: [(f32, &str); 3] = [(2.80, "trunk_knock"), (4.62, "box_bell"), (5.20, "land_turf")];

/// He is his own referee: out! Two steps to a box that is not there, the door shut, two minutes, and over the boards.
static SIN_BIN: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let angry = face(&[(ANGRY, 1.0), (JAW, 0.3)]);
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    let base = hold_club().with(|p| {
        p.look = v(0.4, -0.2, 0.9);
        p.face = angry;
    });
    let me = base.with(|p| {
        p.chest = v(0.0, -7.0, 0.0);
        p.look = v(0.0, 0.05, 1.0);
        p.hands[1] = hand(v(-0.10, 1.26, 0.34), v(0.1, 0.0, -1.0), v(0.8, 0.45, 0.0), 0.5);
        p.face = face(&[(SURPRISE, 0.8), (BROWS, 1.0), (JAW, 0.4)]);
    });
    let out = base.with(|p| {
        p.chest = v(-14.0, -5.0, 0.0);
        p.look = v(-0.7, 0.0, 0.7);
        p.hands[1] = Hand { point: 1.0, ..hand(v(-0.66, 1.42, 0.28), v(0.0, -1.0, 0.1), v(-1.0, 0.05, 0.25), 1.0) };
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.75)]);
    });
    let sulky = face(&[(SAD, 0.8), (FROWN, 0.7)]);
    // Shoulders down, off he goes.
    let goes = base.with(|p| {
        p.root = v(-0.30, 0.0, 0.0);
        p.root_yaw = -42.0;
        p.hips.y = -0.03;
        p.chest = v(0.0, 13.0, 0.0);
        p.look = v(0.0, -0.45, 0.9);
        p.hands[1] = hand(v(-0.34, 0.86, 0.14), v(1.0, 0.0, -0.2), v(-0.05, -1.0, 0.2), 0.3);
        p.face = sulky;
    });
    let turns = goes.with(|p| {
        p.root = v(-0.80, 0.0, 0.0);
        p.root_yaw = 10.0;
        p.chest = v(0.0, 8.0, 0.0);
        // The club forward, out of the way of the seat.
        p.shaft = v(0.35, -0.50, 0.80);
        p.grip = v(0.38, 0.90, 0.16);
        p.look = v(0.2, -0.3, 0.9);
    });
    // On a bench that nobody else can see.
    let sits = turns.with(|p| {
        p.root = v(-0.84, 0.0, 0.0);
        p.root_yaw = 22.0;
        p.hips = v(0.0, -0.40, -0.16);
        p.hip = v(0.0, -4.0, 0.0);
        p.chest = v(0.0, 14.0, 0.0);
        p.look = v(0.3, -0.15, 0.9);
        p.grip = v(0.44, 0.62, 0.16);
        p.shaft = v(0.35, -0.52, 0.78);
        p.hands[1] = hand(v(-0.36, 0.66, 0.36), v(0.2, -1.0, 0.0), v(0.1, -0.2, 1.0), 0.3);
    });
    let reaches = sits.with(|p| {
        p.chest = v(-16.0, 8.0, -4.0);
        p.look = v(-0.7, -0.1, 0.8);
        p.hands[1] = hand(v(-0.66, 0.98, 0.34), v(0.6, 0.0, -0.7), v(-0.4, 0.5, 0.8), 0.9);
    });
    let slams = sits.with(|p| {
        p.chest = v(16.0, 18.0, 4.0);
        p.look = v(0.1, -0.1, 1.0);
        p.hands[1] = hand(v(-0.06, 0.96, 0.54), v(0.8, 0.0, -0.5), v(0.4, 0.5, 0.8), 0.9);
        p.face = face(&[(ANGRY, 0.9), (FROWN, 0.5), (0, 0.8), (1, 0.8)]);
    });
    let jolt = slams.with(|p| {
        p.hips.y = -0.37;
        p.chest.y = 10.0;
        p.hands[1].at.z -= 0.05;
    });
    // Elbow on the knee, chin on the fist, and nobody is looked at.
    let sulks = sits.with(|p| {
        // That shoulder back, or the arm has no room to fold.
        p.chest = v(-16.0, 26.0, -8.0);
        p.look = v(0.36, -0.08, 0.9);
        p.tilt = -10.0;
        p.hands[1] = Hand {
            elbow: v(-0.5, -0.8, 0.2),
            chin: 1.0,
            by: v(0.01, -0.035, 0.025),
            ..fist(v(-0.02, 0.88, 0.30), v(0.35, 0.9, 0.1))
        };
        p.face = face(&[(FROWN, 1.0), (ANGRY, 0.45)]);
    });
    let tap = |up: f32, p: Pose| p.with(|p| p.feet[0].heel = 24.0 * up);
    let sighs = sulks.with(|p| {
        p.chest.y = 31.0;
        p.look = v(0.3, -0.35, 0.9);
        p.face = face(&[(SAD, 0.8), (FROWN, 0.6), (JAW, 0.25), (0, 0.7), (1, 0.7)]);
    });
    // Up to the clock.
    let looks = sits.with(|p| {
        p.chest = v(0.0, 6.0, 0.0);
        p.look = v(0.1, 0.55, 0.8);
        p.tilt = 6.0;
        p.face = face(&[(BROWS, 1.0), (SURPRISE, 0.3)]);
    });
    let fists = |p: Pose, at: Vec3| p.with(|p| p.hands[1] = Hand { palm: v(0.9, 0.0, -0.35), ..fist(at, v(-0.1, 1.0, 0.1)) });
    let crouch = fists(looks, v(-0.44, 0.88, 0.40)).with(|p| {
        p.hips = v(0.0, -0.30, 0.02);
        p.chest.y = 26.0;
        p.look = v(0.0, 0.1, 1.0);
        p.face = face(&[(LAUGH, 0.8), (BROWS, 1.0), (SURPRISE, 0.3)]);
    });
    let over = fists(base, v(-0.46, 1.60, 0.34)).with(|p| {
        p.root = v(-0.78, 0.0, 0.40);
        p.root_yaw = 26.0;
        p.hips.y = 0.16;
        p.chest.y = 0.0;
        p.look = v(0.0, 0.1, 1.0);
        p.face = face(&[(LAUGH, 1.0), (JAW, 0.8), (BROWS, 0.8)]);
    });
    let lands = fists(over, v(-0.44, 1.24, 0.36)).with(|p| {
        p.root = v(-0.76, 0.0, 0.66);
        p.hips.y = -0.13;
        p.chest.y = 17.0;
    });
    let ready = fists(lands, v(-0.42, 1.40, 0.36)).with(|p| {
        p.hips.y = -0.02;
        p.chest.y = -3.0;
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.8), (BROWS, 0.4)]);
    });
    let keys = vec![
        key(0.0, Flow, base),
        key(0.34, Flow, me),
        key(0.72, Flow, me),
        // The hand turns over on the way.
        key(
            0.90,
            Flow,
            between(&me, &out, 0.5).with(|p| {
                p.hands[1] = Hand { point: 0.6, ..hand(v(-0.38, 1.34, 0.50), v(0.8, -0.6, 0.0), v(-0.05, 0.3, 1.0), 0.8) }
            }),
        ),
        key(1.12, Out, out),
        key(1.28, Flow, out),
        key(1.66, Flow, goes),
        key(2.02, Flow, turns),
        key(2.30, In, sits.with(|p| p.hips.y = -0.44)),
        key(2.42, Out, sits),
        key(2.62, Flow, reaches),
        key(2.80, In, slams),
        key(2.90, Out, jolt),
        key(3.20, Flow, sulks),
        key(3.34, Out, tap(1.0, sulks)),
        key(3.46, In, tap(0.0, sulks)),
        key(3.58, Out, tap(1.0, sulks)),
        key(3.70, In, tap(0.0, sulks)),
        key(3.90, Flow, sighs),
        key(4.08, Flow, sighs),
        key(
            4.20,
            Flow,
            sighs.with(|p| {
                p.hands[1] = Hand { curl: 1.0, ..hand(v(-0.24, 0.76, 0.46), v(0.6, -0.6, -0.3), v(0.2, 0.5, 0.8), 1.0) }
            }),
        ),
        key(4.40, Flow, looks),
        key(4.56, Flow, looks),
        key(
            4.68,
            Flow,
            between(&looks, &crouch, 0.5)
                .with(|p| (p.hands[1].palm, p.hands[1].fingers) = (v(0.6, -0.7, 0.0), v(0.0, 0.5, 0.85))),
        ),
        key(4.82, Flow, crouch),
        key(5.00, Flow, over),
        key(5.20, Flow, lands),
        key(5.46, Flow, ready),
    ];
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(1, 1.22, 0.26, v(-0.44, 0.0, 0.10), -46.0, 0.06),
        step(0, 1.46, 0.28, v(-0.40, 0.0, 0.20), -30.0, 0.06),
        step(1, 1.70, 0.24, v(-1.06, 0.0, 0.20), 0.0, 0.08),
        step(0, 1.92, 0.24, v(-0.58, 0.0, 0.34), 38.0, 0.08),
        // Over the boards with both.
        step(1, 4.80, 0.34, v(-0.94, 0.0, 0.70), 8.0, 0.38),
        step(0, 4.84, 0.35, v(-0.54, 0.0, 0.84), 40.0, 0.38),
    ];
    Score { long: 5.46, faces: CAMERA, turns: (0.05, 0.5), keys, steps }
});

/// What somebody says with their hands about a ball in the air, by whether it comes down well.
pub fn says(style: SwingStyle, good: bool) -> Option<&'static Score> {
    match style {
        SwingStyle::SlapShot => Some(if good { &GOAL } else { &NO_GOAL }),
        _ => None,
    }
}

/// Over on one leg he bends the ball round with all of his body. Then he is the referee: two fingers, a whistle, and the
/// arm says it: there, a goal!
static GOAL: LazyLock<Score> = LazyLock::new(|| referee(true));
/// Or both arms cut it out: that one does not count.
static NO_GOAL: LazyLock<Score> = LazyLock::new(|| referee(false));

/// Seconds until he blows it.
pub const WHISTLE: f32 = 1.04;

fn referee(good: bool) -> Score {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let base = hold_club().with(|p| {
        p.look = v(0.0, 0.03, 1.0);
        p.face = face(&[(BROWS, 0.5)]);
    });
    // Come on, that way!
    let steers = |push: f32| {
        base.with(|p| {
            p.hips = v(0.15, -0.03, 0.0);
            p.hip.z = -9.0;
            p.chest = v(6.0, 2.0, -24.0);
            p.tilt = -10.0;
            p.grip = v(0.52, 1.06, 0.20);
            p.shaft = v(0.85, -0.55, 0.30);
            p.baton = 1.0;
            p.look = v(0.35, 0.15, 0.9);
            p.hands[1] =
                Hand { curl: 0.05, ..hand_at(v(-0.50 + 0.12 * push, 1.42, 0.28), v(0.55, -0.8, 0.1), v(-0.75, 0.5, 0.45)) };
            p.face = face(&[(JAW, 0.7 + 0.2 * push), (ANGRY, 0.4), (BROWS, 0.5)]);
        })
    };
    let cuts = |out: f32| {
        base.with(|p| {
            p.hips = v(0.0, -0.12, -0.03);
            p.chest = v(0.0, 22.0 - 6.0 * out, 0.0);
            p.grip = v(0.30 + 0.26 * out, 1.02 + 0.06 * out, 0.42 - 0.20 * out);
            p.shaft = v(0.85, -0.25, 0.45);
            p.baton = 1.0;
            let at = v(-0.06 - 0.54 * out, 1.04 + 0.08 * out, 0.52 - 0.30 * out);
            p.hands[1] = hand_at(at, v(0.0, -1.0, 0.1), v(0.35 - 1.2 * out, 0.0, 0.8 - 0.3 * out));
            p.look = v(0.0, 0.02, 1.0);
            p.face = face(&[(JAW, 0.7), (ANGRY, 0.6), (FROWN, 0.6)]);
        })
    };
    let whistles = base.with(|p| {
        p.chest = v(0.0, 7.0, 0.0);
        p.look = v(0.0, -0.02, 1.0);
        p.hands[1] = Hand {
            curl: 0.7,
            point: 1.0,
            chin: 1.0,
            by: v(-0.075, -0.03, 0.125),
            ..hand_at(v(-0.10, 1.50, 0.30), v(0.2, 0.1, -0.95), v(0.80, 0.55, 0.12))
        };
        p.face = face(&[(ANGRY, 0.5), (FROWN, 0.3), (0, 0.6), (1, 0.6)]);
    });
    let says = base.with(|p| {
        // All of him turns to where the ball flies, and the arm goes there straight from the shoulder. The eyes stay with us.
        p.root_yaw = 34.0;
        p.chest = v(12.0, 3.0, 0.0);
        p.look = v(-0.45, 0.02, 0.9);
        p.hands[1] = Hand { curl: 1.0, point: 1.0, ..hand_at(v(-0.10, 1.42, 0.60), v(0.1, -1.0, 0.0), v(0.28, 0.06, 0.95)) };
        p.face = face(&[(ANGRY, 0.5), (JAW, 0.7)]);
    });
    let holds = says.with(|p| {
        p.hips.y = -0.01;
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.6), (BROWS, 0.5)]);
    });
    let mut keys = vec![
        key(0.0, Flow, base),
        key(0.28, Out, steers(0.0)),
        key(0.42, Flow, steers(1.0)),
        key(0.56, Flow, steers(0.0)),
        key(0.68, Flow, steers(1.0)),
        key(
            0.86,
            Flow,
            between(&steers(0.0), &whistles, 0.6).with(|p| {
                p.hands[1] = Hand { curl: 0.4, ..hand_at(v(-0.42, 1.34, 0.42), v(0.6, -0.5, -0.3), v(0.1, 0.6, 0.7)) };
            }),
        ),
        key(WHISTLE, Flow, whistles),
        key(1.28, Flow, whistles),
    ];
    // The hand leaves the mouth to the front first, so that the elbow stays below it.
    let leaves = |to: &Pose| {
        between(&whistles, to, 0.45).with(|p| {
            p.hands[1] = Hand { curl: 0.8, point: 0.6, ..hand_at(v(-0.28, 1.46, 0.46), v(0.5, -0.3, -0.5), v(0.1, 0.85, 0.45)) };
        })
    };
    // Down past his front, not behind the shoulder.
    let sinks = |from: &Pose| {
        between(from, &base, 0.5).with(|p| {
            p.hands[1] = Hand { curl: 0.3, ..hand_at(v(-0.40, 1.24, 0.40), v(0.5, -0.6, 0.1), v(0.1, 0.35, 0.9)) };
        })
    };
    if good {
        keys.extend([
            key(1.42, Flow, leaves(&says)),
            key(1.62, Out, says),
            key(1.80, Flow, says),
            key(1.96, Flow, holds),
            key(2.30, Flow, holds),
            key(2.54, Flow, sinks(&holds)),
        ]);
    } else {
        keys.push(key(1.40, Flow, leaves(&cuts(0.0))));
        keys.extend([(1.56, 0.0), (1.72, 1.0), (1.90, 0.0), (2.06, 1.0), (2.30, 1.0)].map(|(at, out)| key(at, Flow, cuts(out))));
        keys.push(key(2.54, Flow, sinks(&cuts(1.0))));
    }
    keys.push(key(2.78, Flow, base));
    let step = |at, long, to, yaw| Step { foot: 1, at, long, to, yaw, high: 0.0 };
    let steps = vec![step(0.04, 0.26, v(-0.44, 0.32, -0.04), -14.0), step(0.74, 0.20, v(-0.17, 0.0, 0.02), -8.0)];
    Score { long: 2.78, faces: CAMERA, turns: (0.0, 0.35), keys, steps }
}

fn hand_at(at: Vec3, palm: Vec3, fingers: Vec3) -> Hand {
    Hand { at, palm, fingers, ..default() }
}

/// What somebody does before number `n` of their shots, and what they do when nobody plays for a while.
pub fn routine(style: SwingStyle, n: u32) -> Option<&'static Score> {
    match style {
        // Every other time he just stands there and hits it.
        SwingStyle::SlapShot if n.is_multiple_of(2) => Some(&FACE_OFF),
        SwingStyle::Elegant if n % 2 == 1 => Some(&FRAMING),
        SwingStyle::Smooth if n % 3 == 1 => Some(&CHALK),
        _ => None,
    }
}

/// The same before a putt.
pub fn reads(style: SwingStyle, n: u32) -> Option<&'static Score> {
    match style {
        SwingStyle::Smooth if n.is_multiple_of(2) => Some(&LEVEL),
        _ => None,
    }
}

pub fn idle(style: SwingStyle, _n: u32) -> Option<&'static Score> {
    match style {
        SwingStyle::SlapShot => Some(&LABEL),
        SwingStyle::Smooth => Some(&BALANCE),
        _ => None,
    }
}

/// What somebody has to say about the great shot of a rival, before their own.
pub fn rival(style: SwingStyle) -> Option<&'static Score> {
    match style {
        SwingStyle::SlapShot => Some(&SLOW_CLAP),
        _ => None,
    }
}

/// What somebody does who has lost a hole of a match, beside whoever won it.
pub fn beaten(style: SwingStyle) -> Option<&'static Score> {
    Some(match style {
        SwingStyle::SlapShot => &SLOW_CLAP,
        SwingStyle::Elegant => &FRAMING,
        SwingStyle::Smooth => &CHALK,
        SwingStyle::Punch
        | SwingStyle::Clockwork
        | SwingStyle::Whirl
        | SwingStyle::Flourish
        | SwingStyle::Flow
        | SwingStyle::Axe
        | SwingStyle::Aria
        | SwingStyle::Prowl
        | SwingStyle::Spring
        | SwingStyle::Drive
        | SwingStyle::Still => return None,
    })
}

/// Where the ball lies for whoever wrote a routine.
pub const BALL: Vec3 = Vec3::new(0.05, 0.0, 0.85);

/// Over the ball as over a puck that somebody is about to drop: two taps, a long stare, and one of them flinches.
static FACE_OFF: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let base = hold_club().with(|p| p.look = v(0.05, -0.6, 0.75));
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    // One hand on the knee, the stick beside the ball.
    let low = |x: f32, up: f32| {
        base.with(|p| {
            p.hips = v(0.0, -0.25, -0.17);
            p.hip.y = 22.0;
            p.chest = v(4.0, 40.0, 0.0);
            p.grip = v(0.42 + 0.03 * x, 0.68 + 0.07 * up, 0.28);
            p.shaft = v(0.24 - 0.12 * x, -0.62 + 0.38 * up, 0.76);
            p.hands[1] = hand(v(-0.35, 0.69, 0.25), v(0.25, -1.0, -0.1), v(0.1, -0.55, 0.85), 0.35);
            p.look = v(0.08, -0.62, 0.70);
            p.face = face(&[(ANGRY, 0.7), (FROWN, 0.3)]);
        })
    };
    let ready = between(&base, &low(0.0, 0.4), 0.5).with(|p| {
        p.hands[1].at = v(-0.42, 0.84, 0.24);
    });
    // Nose nearer and nearer.
    let stares = |k: f32| {
        low(0.0, 0.0).with(|p| {
            p.hips.y -= 0.02 * k;
            p.chest.y += 11.0 * k;
            p.hips.z += 0.05 * k;
            p.hands[1].at += v(-0.01, 0.03, 0.0) * k;
            p.tilt = 11.0 * k;
            p.face = face(&[(ANGRY, 0.8), (0, 0.45 * k), (1, 0.45 * k)]);
        })
    };
    // Who blinks first? He does, and is a yard away before he knows it.
    let starts = base.with(|p| {
        p.root = v(-0.02, 0.0, -0.26);
        p.hips = v(0.0, -0.04, -0.04);
        p.chest = v(-8.0, -16.0, 0.0);
        p.look = v(0.10, -0.62, 0.78);
        p.grip = v(0.44, 0.96, 0.20);
        p.shaft = v(0.40, -0.50, 0.78);
        p.hands[1] = hand(v(-0.46, 1.30, 0.36), v(0.1, -0.2, 1.0), v(-0.2, 1.0, 0.1), 0.15);
        p.face = face(&[(SURPRISE, 1.0), (BROWS, 1.0), (JAW, 0.6)]);
    });
    // Respect.
    let wonders = base.with(|p| {
        p.root = v(-0.02, 0.0, -0.22);
        p.hips = v(0.0, -0.06, -0.06);
        p.chest = v(6.0, 16.0, 5.0);
        p.look = v(0.10, -0.62, 0.78);
        p.tilt = -13.0;
        p.hands[1] = hand(v(-0.42, 0.98, 0.26), v(0.6, -0.7, 0.0), v(0.0, 0.1, 1.0), 0.35);
        p.face = face(&[(BROWS, 1.0), (SMIRK, 0.8), (SURPRISE, 0.2)]);
    });
    // A look over the shoulder at us first: watch this.
    let watch = low(0.3, 0.1).with(|p| {
        p.hips.y = -0.21;
        p.chest = v(-20.0, 28.0, 0.0);
        p.look = v(-0.95, 0.12, 0.45);
        p.tilt = -6.0;
        p.face = face(&[(SMIRK, 1.0), (BROWS, 1.0), (1, 0.35)]);
    });
    let keys = vec![
        key(0.0, Flow, base),
        key(0.32, Flow, ready),
        key(0.66, Flow, low(0.0, 1.0)),
        key(0.80, In, low(0.0, 0.0)),
        key(0.98, Out, low(0.6, 1.0)),
        key(1.12, In, low(0.6, 0.0)),
        key(1.42, Flow, watch),
        key(1.74, Flow, watch),
        key(2.02, Flow, stares(0.3)),
        key(2.46, Flow, stares(1.0)),
        key(2.62, Flow, stares(1.0)),
        key(2.71, Flow, between(&stares(1.0), &starts, 0.5).with(|p| p.hands[1].at = v(-0.54, 1.02, 0.36))),
        key(2.82, Over(0.04), starts),
        key(3.12, Flow, starts),
        key(3.42, Flow, wonders),
        key(3.58, Flow, wonders.with(|p| p.look.y = -0.76)),
        key(3.76, Flow, wonders),
    ];
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(1, 0.16, 0.24, v(-0.32, 0.0, 0.10), -24.0, 0.07),
        step(0, 0.34, 0.24, v(0.32, 0.0, 0.10), 24.0, 0.07),
        // A hop backwards with both.
        step(1, 2.61, 0.17, v(-0.20, 0.0, -0.22), -18.0, 0.10),
        step(0, 2.62, 0.19, v(0.20, 0.0, -0.14), 18.0, 0.10),
    ];
    Score { long: 3.76, faces: 0.0, turns: (0.0, 0.1), keys, steps }
});

/// Something in the collar. He goes after it like a dog after its tail, once round and a bit, and gets it.
static LABEL: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    let base = hold_club().with(|p| p.look = v(0.2, -0.1, 1.0));
    let itch = |side: f32| {
        base.with(|p| {
            p.hips.x = 0.04 * side;
            p.chest = v(16.0 * side, 3.0, 15.0 * side);
            p.tilt = -20.0 * side;
            p.look = v(-0.2 * side, 0.0, 1.0);
            p.face = face(&[(FROWN, 0.8), (ANGRY, 0.3), (0, 0.4), (1, 0.4)]);
        })
    };
    // Over the shoulder after it.
    let grabs = |yaw: f32, k: f32| {
        base.with(|p| {
            p.root_yaw = yaw;
            p.hips.y = -0.05 - 0.02 * k;
            p.chest = v(-14.0, 6.0, 5.0);
            p.tilt = 8.0;
            p.look = v(-0.9, 0.05, 0.45);
            p.hands[1] = Hand {
                elbow: v(-0.7, 0.6, 0.0),
                ..hand(v(-0.25, 1.60 + 0.03 * k, 0.06), v(0.5, -0.4, -0.6), v(0.3, 0.45, -0.8), 0.45)
            };
            p.face = face(&[(ANGRY, 0.6), (JAW, 0.4), (FROWN, 0.4)]);
        })
    };
    // Up beside the ear with the palm to the back, from there it tips over the shoulder.
    let beside = |p: Pose, at: Vec3| {
        p.with(|p| p.hands[1] = Hand { elbow: v(-0.4, 0.3, 0.0), ..hand(at, v(0.25, -0.1, -1.0), v(-0.35, 0.95, 0.0), 0.35) })
    };
    // Round to the camera behind him, by way of everywhere else.
    const END: f32 = -450.0;
    let (from, until) = (1.54, 3.25);
    let mut keys = vec![
        key(0.0, Flow, base),
        key(0.46, Flow, itch(1.0)),
        key(0.68, Flow, itch(-1.0)),
        key(0.88, Flow, itch(0.7)),
        key(1.06, Flow, itch(0.0).with(|p| p.hands[1] = hand(v(-0.54, 1.04, 0.34), v(0.7, -0.6, -0.3), v(-0.2, 0.3, 0.9), 0.3))),
        key(1.28, Flow, beside(between(&base, &grabs(0.0, 0.0), 0.6), v(-0.58, 1.42, 0.26))),
        key(from, Flow, grabs(0.0, 0.0)),
    ];
    for i in 1..10 {
        let k = i as f32 / 10.0;
        keys.push(key(from + (until - from) * k, Flow, grabs(END * smooth(k * 0.86 + 0.07), (i % 2) as f32)));
    }
    let dizzy = |side: f32| {
        base.with(|p| {
            p.root_yaw = END;
            p.hips = v(0.05 * side, -0.05, 0.0);
            p.chest = v(4.0 * side, 4.0, 10.0 * side);
            p.tilt = 9.0 * side;
            p.look = v(0.15 * side, 0.05, 1.0);
            p.hands[1] = hand(v(-0.52, 1.16, 0.20), v(0.0, -1.0, 0.1), v(-0.9, 0.2, 0.3), 0.2);
            p.face = face(&[(0, 0.6), (1, 0.6), (SURPRISE, 0.5), (JAW, 0.3)]);
        })
    };
    let pulls = grabs(END, 0.0).with(|p| {
        p.look = v(-0.2, 0.05, 1.0);
        p.face = face(&[(ANGRY, 0.9), (JAW, 0.2), (0, 0.7), (1, 0.7)]);
    });
    let has = base.with(|p| {
        p.root_yaw = END;
        p.chest = v(4.0, 4.0, 0.0);
        p.look = v(-0.12, -0.12, 1.0);
        p.hands[1] = hand(v(-0.14, 1.42, 0.46), v(0.5, 0.0, -0.8), v(0.45, 0.85, 0.1), 0.75);
        p.face = face(&[(BROWS, 1.0), (SURPRISE, 0.4)]);
    });
    // Up to the light with it.
    let shows = has.with(|p| {
        p.chest = v(-6.0, -7.0, -3.0);
        p.look = v(-0.38, 0.42, 0.9);
        p.tilt = -8.0;
        p.hands[1] = hand(v(-0.40, 1.80, 0.36), v(0.3, 0.0, -1.0), v(0.10, 1.0, 0.0), 0.75);
        p.face = face(&[(BROWS, 1.0), (SURPRISE, 0.3), (0, 0.5), (JAW, 0.15)]);
    });
    let throws = has.with(|p| {
        p.chest = v(-10.0, -3.0, 0.0);
        p.look = v(0.0, 0.04, 1.0);
        p.hands[1] = hand(v(-0.46, 1.52, 0.22), v(0.4, 0.2, -0.9), v(-0.1, 1.0, 0.0), 0.2);
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.8)]);
    });
    let glad = |side: f32| {
        base.with(|p| {
            p.root_yaw = END;
            p.chest = v(5.0 * side, -2.0, 4.0 * side);
            p.look = v(0.0, 0.04, 1.0);
            p.face = face(&[(SMIRK, 1.0), (SMILE, 1.0), (0, 0.5), (1, 0.5)]);
        })
    };
    keys.extend([
        key(until, Flow, grabs(END, 0.0)),
        key(3.42, Flow, beside(between(&grabs(END, 0.0), &dizzy(1.0), 0.5), v(-0.58, 1.50, 0.22))),
        key(3.66, Flow, dizzy(1.0)),
        key(3.82, Flow, dizzy(-1.0)),
        key(3.98, Flow, dizzy(0.4)),
        key(4.14, Flow, beside(between(&dizzy(0.2), &pulls, 0.5), v(-0.58, 1.46, 0.18))),
        key(4.34, Flow, pulls),
        key(4.42, Flow, pulls),
        key(4.68, Flow, has),
        key(4.98, Flow, shows),
        key(5.40, Flow, shows),
        key(5.70, Flow, throws),
        key(5.92, Flow, glad(0.5).with(|p| p.hands[1] = hand(v(-0.62, 1.24, 0.36), v(0.2, -1.0, 0.0), v(-0.4, 0.2, 0.9), 0.25))),
        key(6.14, Flow, glad(1.0)),
        key(6.32, Flow, glad(-1.0)),
        key(6.50, Flow, glad(0.0)),
    ]);
    // Small steps round one spot.
    let mut steps = vec![];
    for i in 0..5 {
        for (n, foot) in [1usize, 0].into_iter().enumerate() {
            let k = (i as f32 + 0.5 * n as f32) / 5.0;
            let yaw = END * smooth(((k + 0.12) * 0.86 + 0.07).min(1.0));
            let yaw = if i == 4 { END } else { yaw };
            let to = Quat::from_rotation_y(yaw.to_radians()) * v(if foot == 0 { 0.17 } else { -0.17 }, 0.0, 0.08);
            steps.push(Step {
                foot,
                at: from + (until - from) * k,
                long: 0.19,
                to,
                yaw: yaw + if foot == 0 { 16.0 } else { -16.0 },
                high: 0.05,
            });
        }
    }
    Score { long: 6.50, faces: 0.0, turns: (0.0, 0.1), keys, steps }
});

/// One. Two. And then he means it.
static SLOW_CLAP: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    // To whoever sits before the screen: it was one of them.
    const ROUND: f32 = -78.0;
    let away = hold_club().with(|p| p.look = v(0.8, 0.05, 0.5));
    let cool = face(&[(FROWN, 0.5), (0, 0.45), (1, 0.45)]);
    let base = hold_club().with(|p| {
        p.root_yaw = ROUND;
        p.chest = v(0.0, -5.0, 0.0);
        p.look = v(0.0, 0.02, 1.0);
        p.grip = v(0.12, 1.06, 0.42);
        p.shaft = v(0.72, -0.28, 0.62);
        p.face = cool;
    });
    // The free hand comes down on the one with the club.
    let open = |k: f32, warm: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                elbow: v(-0.5, 0.1, 0.0),
                ..hand(v(0.09 - 0.47 * k, 1.13 + 0.28 * k, 0.50 - 0.08 * k), v(0.55, -0.80, -0.1), v(0.45, 0.25, 0.85), 0.15)
            };
            p.chest.y = -5.0 + 8.0 * (1.0 - k) * (0.6 + warm);
            p.chest.x = 10.0 * (0.5 - k);
            p.hips.y = -0.03 * (1.0 - k) * warm;
            p.look.y = 0.02 - 0.10 * (1.0 - k) * (1.0 - warm);
            p.face = if warm > 0.5 { face(&[(LAUGH, 0.7 * warm), (SMILE, 0.6), (BROWS, 0.6)]) } else { cool };
        })
    };
    let you = base.with(|p| {
        p.chest = v(9.0, 4.0, 4.0);
        p.tilt = -8.0;
        p.grip = v(0.32, 0.94, 0.20);
        p.shaft = v(0.36, -0.70, 0.56);
        p.hands[1] = Hand { point: 1.0, ..hand(v(-0.30, 1.38, 0.56), v(1.0, -0.15, 0.0), v(0.12, 0.10, 1.0), 1.4) };
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.8), (0, 1.0), (BROWS, 0.3)]);
    });
    let mut keys = vec![key(0.0, Flow, away), key(0.46, Flow, base.mix(&open(1.0, 0.0), 0.5)), key(0.80, Flow, open(1.0, 0.0))];
    for (at, next, warm) in
        [(0.94, 1.30, 0.0), (1.52, 1.86, 0.0), (2.06, 2.20, 0.7), (2.32, 2.46, 1.0), (2.58, 2.72, 1.0), (2.84, 3.00, 1.0)]
    {
        keys.extend([key(at, In, open(0.0, warm)), key(next, Flow, open(1.0, warm))]);
    }
    keys.extend([key(3.28, Out, you), key(3.60, Flow, you), key(3.90, Flow, you.with(|p| p.look.y = -0.10))]);
    let mut steps = vec![];
    for (i, (foot, at)) in [(1usize, 0.06), (0, 0.24), (1, 0.42), (0, 0.58)].into_iter().enumerate() {
        let yaw = if i < 2 { ROUND * 0.5 } else { ROUND };
        let side = if foot == 0 { 1.0 } else { -1.0 };
        let to = Quat::from_rotation_y(yaw.to_radians()) * v(0.17 * side, 0.0, 0.08);
        steps.push(Step { foot, at, long: 0.20, to, yaw: yaw + 16.0 * side, high: 0.05 });
    }
    Score { long: 3.90, faces: 0.0, turns: (0.0, 0.1), keys, steps }
});

/// Weight on one leg, turned a little, chin level.
fn poses() -> Pose {
    hold_club().with(|p| {
        p.hips = v(-0.055, -0.01, 0.0);
        p.hip = v(8.0, 0.0, -8.0);
        p.chest = v(-7.0, -4.0, 6.0);
        p.look = v(0.0, 0.02, 1.0);
        p.tilt = 5.0;
        p.face = face(&[(SMILE, 0.8), (SMIRK, 0.2)]);
    })
}

fn on_hip(p: Pose) -> Pose {
    p.with(|p| {
        p.hands[1] = hip_hand(1);
        p.hands[1].at += v(-0.085, 0.03, 0.0);
    })
}

/// A club on the ground is a microphone on its stand. One word, she lets go, and has it with the foot. She does not look.
static MIC_DROP: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    // From the side, so that all of it can be seen.
    const ROUND: f32 = -58.0;
    let base = poses().with(|p| {
        p.root_yaw = ROUND;
        p.look = v(0.75, 0.05, 0.65);
    });
    // `tip` is how far the club leans to her, degrees.
    let stand = |tip: f32| {
        base.with(|p| {
            let (s, c) = tip.to_radians().sin_cos();
            p.stands = 1.0;
            p.grip = v(0.15, 0.0, 0.66);
            // Past the knee on the outside.
            p.shaft = v(-0.30 * (s - 0.15).max(0.0), -c, s);
            p.club_face = v(1.0, 0.0, 0.0);
            p.baton = 1.0;
        })
    };
    let sings = |jaw: f32, low: f32, tip: f32| {
        stand(tip).with(|p| {
            p.hips = v(0.0, -0.03 - 0.03 * low, -0.05 * low);
            p.hip = v(0.0, 6.0 * low, 0.0);
            p.chest = v(8.0 + 4.0 * low, 14.0 + 11.0 * low, 0.0);
            p.look = v(0.62, -0.05, 0.78);
            p.hands[0].elbow = v(1.3, 0.5, 0.0);
            p.hands[1] = hand(v(-0.42 - 0.10 * low, 1.06 + 0.22 * low, 0.32), v(0.1, 0.9, 0.4), v(-0.8, 0.35, 0.5), 0.2);
            p.face = face(&[(SMIRK, 0.6), (JAW, jaw), (BROWS, 0.5), (0, 0.3), (1, 0.3)]);
        })
    };
    let proud = |tip: f32, foot: f32| {
        stand(tip).with(|p| {
            p.hands[0] = hand(v(0.40, 1.16, 0.34), v(-0.2, 0.9, 0.2), v(0.7, 0.35, 0.6), 0.1);
            p.hands[1] = sings(0.0, 1.0, 0.0).hands[1];
            p.hips = v(-0.07, -0.02, -0.02 - 0.05 * foot);
            p.chest = v(4.0, -6.0 - 5.0 * foot, 2.0);
            p.tilt = 6.0;
            p.face = face(&[(SMIRK, 1.0), (SMILE, 0.5), (BROWS, 0.6)]);
        })
    };
    let takes = proud(9.0, 0.3).with(|p| {
        p.hands[0].lock = 1.0;
        p.chest.y = 6.0;
    });
    let wink = on_hip(base).with(|p| {
        p.tilt = -5.0;
        p.face = face(&[(SMILE, 1.0), (0, 1.0), (SMIRK, 0.3)]);
    });
    let keys = vec![
        key(0.0, Flow, poses()),
        key(
            0.55,
            Flow,
            base.with(|p| {
                (p.grip, p.shaft, p.root_yaw) = (v(0.36, 0.98, 0.50), v(0.10, -0.62, 0.78), ROUND * 0.6);
                p.hands[1] = Hand { at: v(-0.44, 1.00, 0.24), ..sings(0.0, 0.0, 0.0).hands[1] };
            }),
        ),
        key(1.02, Flow, sings(0.0, 0.0, 8.0)),
        key(1.32, Flow, sings(0.0, 1.0, 8.0)),
        key(1.46, Out, sings(0.7, 1.0, 8.0)),
        key(1.70, Flow, sings(0.05, 1.0, 8.0)),
        key(1.96, Flow, sings(0.0, 0.0, 8.0)),
        key(2.10, Flow, proud(9.0, 0.0)),
        key(2.52, In, proud(50.0, 1.0)),
        key(2.92, Flow, proud(50.0, 1.0)),
        key(3.24, Out, proud(9.0, 0.3)),
        key(3.34, Flow, takes),
        key(3.80, Flow, wink),
        key(4.10, Flow, wink),
        key(4.30, Flow, on_hip(base)),
    ];
    let to = |at: Vec3| Quat::from_rotation_y(ROUND.to_radians()) * at;
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(1, 0.08, 0.24, to(v(-0.13, 0.0, 0.03)), ROUND * 0.7, 0.05),
        step(0, 0.30, 0.24, to(v(0.13, 0.0, 0.08)), ROUND + 12.0, 0.05),
        step(1, 0.52, 0.20, to(v(-0.13, 0.0, 0.03)), ROUND - 14.0, 0.04),
        // Under the shaft, and up with it.
        step(0, 2.20, 0.32, to(v(0.13, 0.07, 0.40)), ROUND + 34.0, 0.0),
        step(0, 2.92, 0.16, to(v(0.13, 0.12, 0.43)), ROUND + 34.0, 0.0),
        step(0, 3.12, 0.28, to(v(0.13, 0.0, 0.12)), ROUND + 14.0, 0.0),
    ];
    Score { long: 4.30, faces: CAMERA, turns: (0.05, 0.60), keys, steps }
});

/// The way of being cross in which she wants another take, and when the slate claps.
pub const SLATE: u32 = 1;
pub const CLAPS: f32 = 1.56;

/// Cut, cut. That was the rehearsal. Slate, from the top, and the smile is on.
static CUT: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let hand = |at, palm, fingers, curl| Hand { at, palm, fingers, curl, ..default() };
    let base = poses().with(|p| p.face = face(&[(SMIRK, 0.4), (FROWN, 0.3)]));
    let sighs = base.with(|p| {
        p.chest = v(0.0, 6.0, 2.0);
        p.look = v(0.1, -0.22, 1.0);
        p.face = face(&[(0, 1.0), (1, 1.0), (FROWN, 0.5)]);
    });
    // A flat hand wipes it all away.
    let wipes = |x: f32| {
        base.with(|p| {
            p.chest = v(-12.0 * x, 2.0, 1.0);
            p.look = v(0.0, 0.0, 1.0);
            p.hands[1] = hand(v(-0.24 - 0.26 * x, 1.18, 0.46), v(0.0, -1.0, 0.1), v(0.10 - 0.45 * x, 0.05, 0.9), 0.0);
            p.face = face(&[(FROWN, 0.4), (JAW, 0.25), (BROWS, 0.5)]);
        })
    };
    let slate = |up: f32| {
        base.with(|p| {
            p.grip = v(0.06, 1.14, 0.52);
            p.shaft = v(0.72, -0.28, 0.62);
            p.chest = v(10.0, 3.0 * (1.0 - up), 0.0);
            p.hands[1] = Hand {
                elbow: v(-0.8, 0.3, 0.2),
                ..hand(v(0.05 - 0.25 * up, 1.23 + 0.25 * up, 0.53 - 0.05 * up), v(0.45, -0.9, 0.0), v(0.55, 0.25, 0.8), 0.0)
            };
            p.look = v(0.0, 0.02, 1.0);
            p.face = face(&[(SMIRK, 0.6), (BROWS, 0.7), (JAW, 0.2 * up)]);
        })
    };
    // Once more from the top.
    let again = |a: f32| {
        base.with(|p| {
            p.chest = v(0.0, -4.0, 4.0);
            p.tilt = 6.0;
            p.hands[1] = Hand {
                point: 1.0,
                ..hand(v(-0.36 + 0.07 * a.cos(), 1.42 + 0.06 * a.sin(), 0.36), v(0.85, 0.1, -0.5), v(0.12, 1.0, 0.15), 1.2)
            };
            p.face = face(&[(SMIRK, 0.8), (BROWS, 0.6)]);
        })
    };
    let shines = on_hip(poses()).with(|p| p.face = face(&[(SMILE, 1.0), (BROWS, 0.35)]));
    let mut keys = vec![
        key(0.0, Flow, base),
        key(0.30, Flow, sighs),
        key(0.46, Flow, sighs),
        key(0.72, Flow, wipes(-0.2)),
        key(0.90, Flow, wipes(1.0)),
        key(1.08, Flow, wipes(-0.2)),
        key(1.26, Flow, wipes(0.8)),
        key(1.42, Flow, slate(1.0)),
        key(CLAPS, Flow, slate(0.0)),
        key(1.72, Flow, slate(0.14)),
        key(
            1.94,
            Flow,
            slate(0.4).with(|p| {
                p.hands[1] =
                    Hand { elbow: v(-0.8, 0.0, 0.2), ..hand(v(-0.34, 1.36, 0.54), v(0.7, -0.4, -0.4), v(0.2, 0.8, 0.5), 0.5) }
            }),
        ),
    ];
    for i in 0..9 {
        keys.push(key(2.16 + 0.085 * i as f32, Flow, again(i as f32 * std::f32::consts::FRAC_PI_2)));
    }
    keys.extend([key(3.16, Flow, shines), key(3.60, Flow, shines)]);
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![step(1, 0.10, 0.26, v(-0.13, 0.0, 0.05), -14.0, 0.05), step(0, 0.34, 0.26, v(0.13, 0.0, 0.16), 22.0, 0.05)];
    Score { long: 3.60, faces: CAMERA, turns: (0.05, 0.55), keys, steps }
});

/// The club leans on the hip with nobody's hand on it. `out` is for a wider one.
fn leans(p: &mut Pose, out: f32) {
    p.stands = 1.0;
    p.grip = v(0.44 + out, 0.0, 0.16);
    p.shaft = v(0.26, -1.0, 0.12);
    p.club_face = v(1.0, 0.0, 0.0);
    p.baton = 1.0;
}

/// One finger puts the glasses straight, of the left or the right hand.
fn glasses(p: &mut Pose, s: usize, near: f32) {
    let right = Hand {
        at: v(-0.05, 1.46, 0.26),
        chin: 1.0,
        by: v(-0.055, 0.075 - 0.03 * (1.0 - near), 0.150 + 0.05 * (1.0 - near)),
        palm: v(0.35, 0.0, -0.9),
        fingers: v(0.30, 0.95, -0.12),
        curl: 1.35,
        point: 1.0,
        elbow: v(-0.5, -0.1, 0.0),
        ..default()
    };
    let x = |a: Vec3| Vec3::new(if s == 0 { -a.x } else { a.x }, a.y, a.z);
    let [at, by, palm, fingers, elbow] = [right.at, right.by, right.palm, right.fingers, right.elbow].map(x);
    p.hands[s] = Hand { at, by, palm, fingers, elbow, ..right };
}

/// Three, two, one, and it lies over there. She does not even look. Then she does look, and it is all true.
static PROOF: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let base = hold_club().with(|p| {
        p.hands[1].at.x -= 0.03;
        p.face = face(&[(BROWS, 0.15)]);
    });
    // To the hole, for somebody who looks into the camera.
    let there = Quat::from_rotation_y(-CAMERA.to_radians()) * Vec3::X;
    let counts = |n: f32, nod: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(-0.33, 1.56 - 0.04 * nod, 0.34),
                palm: v(0.1, 0.0, 1.0),
                fingers: v(-0.08, 1.0, 0.05),
                curl: 1.35,
                count: n,
                elbow: v(-0.5, -0.2, 0.0),
                ..default()
            };
            p.look = v(0.0, 0.03 - 0.10 * nod, 1.0);
            p.face = face(&[(BROWS, 0.35)]);
        })
    };
    let points = base.with(|p| {
        p.chest = v(42.0, 0.0, 0.0);
        p.hands[1] = Hand {
            at: v(0.0, 1.44, 0.16) + there * 0.42,
            palm: v(0.0, -1.0, 0.0),
            fingers: there,
            curl: 1.35,
            point: 1.0,
            elbow: v(0.0, 0.9, 0.9),
            ..default()
        };
        p.look = v(0.0, 0.03, 1.0);
        p.face = face(&[(BROWS, 0.6), (SMIRK, 0.25)]);
    });
    let looks = |k: f32| {
        points.with(|p| {
            p.look = Vec3::Z.lerp(there, k) + Vec3::Y * 0.03;
            p.face = face(&[(BROWS, 0.4 + 0.6 * k), (SURPRISE, 0.9 * k), (JAW, 0.35 * k)]);
        })
    };
    // Knees up on the spot, both fists going, and not a sound.
    let runs = |side: f32| {
        base.with(|p| {
            p.root.y = 0.03;
            p.hips = v(0.03 * side, -0.02, 0.0);
            p.chest = v(12.0 * side, -8.0, 4.0 * side);
            p.look = v(0.0, 0.30, 1.0);
            p.hands[1] = fist(v(-0.33, 1.52 + 0.16 * side, 0.30), v(0.05, 1.0, 0.1));
            p.grip = v(0.35, 0.97 - 0.05 * side, 0.13);
            p.shaft = v(0.34, -0.76, 0.46);
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.9), (BROWS, 0.8), (0, 0.7), (1, 0.7)]);
        })
    };
    // Somebody has seen it: on one leg, and all of it still in the air.
    let caught = runs(1.0).with(|p| {
        p.root.y = 0.0;
        p.look = v(0.0, 0.02, 1.0);
        p.face = face(&[(BROWS, 1.0), (SURPRISE, 0.3)]);
    });
    let straight = |near: f32| {
        base.with(|p| {
            glasses(p, 1, near);
            p.look = v(0.0, -0.04 * near, 1.0);
            p.face = face(&[(0, 0.5 * near), (1, 0.5 * near)]);
        })
    };
    let end = base.with(|p| p.face = face(&[(SMIRK, 0.7), (BROWS, 0.2)]));
    let keys = vec![
        key(0.0, Flow, base),
        key(0.34, Flow, counts(3.0, 0.0)),
        key(0.46, Flow, counts(3.0, 1.0)),
        key(0.78, Flow, counts(3.0, 0.0)),
        key(0.88, Flow, counts(2.0, 1.0)),
        key(1.12, Flow, counts(2.0, 0.0)),
        key(1.22, Flow, counts(1.0, 1.0)),
        key(1.44, Flow, counts(1.0, 0.0)),
        key(1.70, Out, points),
        key(2.15, Flow, points),
        key(2.45, Flow, looks(1.0)),
        key(2.85, Flow, looks(1.0)),
        key(3.12, Flow, runs(1.0)),
        key(3.30, Flow, runs(-1.0)),
        key(3.48, Flow, runs(1.0)),
        key(3.66, Flow, runs(-1.0)),
        key(3.84, Flow, runs(1.0)),
        key(4.02, Flow, runs(-1.0)),
        key(4.18, Out, caught),
        key(4.62, Flow, caught),
        key(4.98, Flow, straight(0.0)),
        key(5.12, Flow, straight(1.0)),
        key(5.32, Flow, straight(1.0)),
        key(5.68, Flow, end),
        key(5.80, Flow, end),
    ];
    let place = |foot: usize, up: f32| v(if foot == 0 { 0.11 } else { -0.11 }, up, 0.02 + 0.10 * up);
    let yaw = |foot: usize| if foot == 0 { 10.0 } else { -10.0 };
    let mut steps = vec![
        Step { foot: 1, at: 0.06, long: 0.24, to: place(1, 0.0), yaw: yaw(1), high: 0.04 },
        Step { foot: 0, at: 0.28, long: 0.24, to: place(0, 0.0), yaw: yaw(0), high: 0.04 },
    ];
    for i in 0..6 {
        let foot = 1 - i % 2;
        steps.push(Step { foot, at: 2.98 + 0.18 * i as f32, long: 0.24, to: place(foot, 0.0), yaw: yaw(foot), high: 0.36 });
    }
    steps.push(Step { foot: 1, at: 4.06, long: 0.14, to: place(1, 0.30), yaw: yaw(1), high: 0.0 });
    steps.push(Step { foot: 1, at: 4.64, long: 0.26, to: place(1, 0.0), yaw: yaw(1), high: 0.0 });
    Score { long: 5.80, faces: CAMERA, turns: (0.05, 0.50), keys, steps }
});

/// So much too far. No, so much. She needs a bigger error bar, and her arms are not long enough for it.
static ERROR_BAR: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let base = hold_club().with(|p| {
        p.hands[1].at.x -= 0.03;
        p.face = face(&[(FROWN, 0.3)]);
    });
    let there = Quat::from_rotation_y(-CAMERA.to_radians()) * Vec3::X;
    let sets = base.with(|p| {
        leans(p, -0.01);
        p.look = there + Vec3::Y * 0.02;
        p.face = face(&[(FROWN, 0.4), (BROWS, 0.3)]);
    });
    // Half of the bar in metres, and what she looks at.
    let bar = |half: f32, look: Vec3| {
        base.with(|p| {
            leans(p, -0.01);
            // Wide open the arms go to the side and a little up.
            let k = (half / 0.62).min(1.0);
            for (h, side) in p.hands.iter_mut().zip([1.0, -1.0]) {
                *h = Hand {
                    at: v(half * side, 1.30 + 0.08 * k, 0.42 - 0.30 * k),
                    palm: v(-side, 0.0, 0.05),
                    fingers: v(0.25 * k * side, 0.35, 1.0 - 0.3 * k),
                    curl: 0.05,
                    elbow: v(0.5 * side, 0.0, 0.0),
                    ..default()
                };
            }
            p.look = look;
            p.face = face(&[(FROWN, 0.35), (BROWS, 0.2)]);
        })
    };
    let down = |x: f32| v(x, -0.32, 1.0);
    // On her toes for the last inch.
    let most = |side: f32| {
        bar(0.66, v(1.0 * side, 0.02, 0.45)).with(|p| {
            p.root.y = 0.05;
            p.feet[0].heel = 26.0;
            p.feet[1].heel = 26.0;
            p.chest = v(0.0, -8.0, 7.0 * side);
            p.face = face(&[(JAW, 0.5), (BROWS, 1.0), (SURPRISE, 0.6)]);
        })
    };
    // Interesting.
    let shrug = base.with(|p| {
        leans(p, -0.01);
        for (h, side) in p.hands.iter_mut().zip([1.0, -1.0]) {
            *h = Hand {
                at: v(0.42 * side, 1.18, 0.30),
                palm: v(-0.15 * side, 1.0, 0.1),
                fingers: v(0.75 * side, 0.1, 0.65),
                curl: 0.15,
                elbow: v(0.3 * side, -0.3, 0.0),
                ..default()
            };
        }
        p.tilt = 9.0;
        p.look = v(0.0, 0.03, 1.0);
        p.face = face(&[(BROWS, 0.9), (SMIRK, 0.4)]);
    });
    let straight = |near: f32| {
        base.with(|p| {
            leans(p, -0.01);
            p.hands[0].lock = 1.0;
            glasses(p, 1, near);
            p.look = v(0.0, -0.04 * near, 1.0);
            p.face = face(&[(0, 0.5 * near), (1, 0.5 * near)]);
        })
    };
    let keys = vec![
        key(0.0, Flow, base),
        key(0.44, Flow, sets.with(|p| p.hands[0].lock = 1.0)),
        key(0.60, Flow, sets),
        key(0.86, Flow, bar(0.24, there)),
        key(1.08, Flow, bar(0.07, down(0.0))),
        key(1.34, Flow, bar(0.07, v(0.0, 0.03, 1.0))),
        key(1.60, Flow, bar(0.07, there)),
        key(1.90, Out, bar(0.19, down(0.0))),
        key(2.12, Flow, bar(0.19, down(0.0))),
        key(2.36, Out, bar(0.38, down(0.1))),
        key(2.56, Flow, bar(0.38, down(-0.1))),
        key(2.84, Out, most(1.0)),
        key(3.12, Flow, most(1.0)),
        key(3.34, Flow, most(-1.0)),
        key(3.56, Flow, most(-1.0)),
        key(3.92, Flow, shrug),
        key(4.28, Flow, shrug),
        key(4.70, Flow, straight(0.0)),
        key(4.84, Flow, straight(1.0)),
        key(5.02, Flow, straight(1.0)),
        key(5.36, Flow, base.with(|p| p.face = face(&[(BROWS, 0.2)]))),
        key(5.50, Flow, base.with(|p| p.face = face(&[(BROWS, 0.2)]))),
    ];
    let step = |foot, at, to, yaw| Step { foot, at, long: 0.24, to, yaw, high: 0.04 };
    let steps = vec![step(1, 0.06, v(-0.12, 0.0, 0.02), -10.0), step(0, 0.26, v(0.12, 0.0, 0.04), 10.0)];
    Score { long: 5.50, faces: CAMERA, turns: (0.05, 0.50), keys, steps }
});

/// Small steps from the ball round to whoever plays, and none after them.
fn round_to(yaw: f32) -> Vec<Step> {
    let step = |i: usize| {
        let foot = 1 - i % 2;
        let turn = if i < 2 { yaw * 0.5 } else { yaw };
        let side = if foot == 0 { 1.0 } else { -1.0 };
        let to = Quat::from_rotation_y(turn.to_radians()) * v(0.12 * side, 0.0, 0.03);
        Step { foot, at: 0.04 + 0.19 * i as f32, long: 0.20, to, yaw: turn + 10.0 * side, high: 0.05 }
    };
    (0..4).map(step).collect()
}

/// A sum in the air, large and high. She steps back to see all of it, and one number is wrong. Now it is right.
static CHALK: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    // Nearly side on to whoever plays, so that the hand is seen before the sky and not before her.
    const ROUND: f32 = -30.0;
    const BACK: Vec3 = Vec3::new(0.0, 0.0, -0.34);
    let base = hold_club().with(|p| {
        p.root_yaw = ROUND;
        p.hands[1].at.x -= 0.03;
        p.face = face(&[(BROWS, 0.2)]);
    });
    let pen = |x: f32, y: f32| {
        base.with(|p| {
            p.hands[1] = Hand {
                at: v(x, y, 0.50),
                palm: v(0.5, -0.7, 0.2),
                fingers: v(0.05, 0.55, 0.85),
                curl: 1.3,
                point: 1.0,
                elbow: v(-0.8, -0.2, 0.0),
                ..default()
            };
            let up = (y - 1.60).max(0.0);
            p.hips.y = 0.02 * up;
            p.feet[0].heel = 60.0 * up;
            p.feet[1].heel = 60.0 * up;
            p.chest = v(6.0 - 14.0 * (x + 0.15), 2.0 - 16.0 * up, 0.0);
            p.look = v(x * 0.7, (y - 1.45) * 0.9, 1.0);
            p.face = face(&[(FROWN, 0.25), (BROWS, 0.15)]);
        })
    };
    // Hand at the chin, and the head goes with the sum.
    let reads = |side: f32| {
        base.with(|p| {
            p.root += Quat::from_rotation_y(ROUND.to_radians()) * BACK;
            p.hips = v(-0.03, 0.0, -0.03);
            p.chest = v(4.0, -6.0, 3.0);
            p.tilt = 12.0 * side;
            p.look = v(0.05 * side, 0.22, 1.0);
            p.hands[1] = Hand {
                at: v(-0.08, 1.40, 0.26),
                chin: 1.0,
                by: v(-0.045, -0.055, 0.075),
                palm: v(0.35, 0.25, -0.9),
                fingers: v(0.75, 0.60, 0.05),
                curl: 0.9,
                point: 0.6,
                elbow: v(-0.4, -0.4, 0.0),
                ..default()
            };
            p.face = face(&[(FROWN, 0.4 + 0.2 * side), (SMIRK, 0.2)]);
        })
    };
    let sees = reads(-1.0).with(|p| {
        p.tilt = 0.0;
        p.face = face(&[(BROWS, 1.0), (SURPRISE, 0.6), (JAW, 0.35)]);
    });
    // Out with it, flat hand.
    let wipes = |x: f32| {
        pen(-0.20 + 0.11 * x, 1.70).with(|p| {
            p.hands[1].palm = v(0.0, 0.2, 1.0);
            p.hands[1].fingers = v(0.35, 1.0, 0.1);
            (p.hands[1].curl, p.hands[1].point) = (0.12, 0.0);
            p.face = face(&[(FROWN, 0.5), (JAW, 0.2)]);
        })
    };
    let straight = |near: f32| {
        base.with(|p| {
            p.root_yaw = -66.0;
            glasses(p, 1, near);
            p.look = v(0.0, -0.04 * near, 1.0);
            p.face = face(&[(0, 0.5 * near), (1, 0.5 * near), (SMIRK, 0.4)]);
        })
    };
    let lifts = base.with(|p| {
        p.hands[1] = Hand {
            at: v(-0.38, 1.26, 0.36),
            palm: v(0.7, -0.5, 0.0),
            fingers: v(0.0, 0.5, 0.85),
            curl: 0.8,
            point: 0.8,
            ..default()
        }
    });
    let mut keys =
        vec![key(0.0, Flow, base.with(|p| p.root_yaw = 0.0)), key(0.28, Flow, lifts), key(0.50, Flow, pen(0.02, 1.88))];
    // Up and down, from one side of the board to the other. Then the line under it.
    for i in 0..6 {
        let (x, up) = (-0.02 - 0.075 * i as f32, if i % 2 == 0 { -0.20 } else { 0.16 });
        keys.push(key(0.65 + 0.14 * i as f32, Flow, pen(x, 1.70 + up)));
    }
    keys.extend([
        key(1.52, Flow, pen(0.04, 1.42)),
        key(1.74, Out, pen(-0.46, 1.42)),
        key(1.94, Flow, lifts),
        key(2.24, Flow, reads(1.0)),
        key(2.56, Flow, reads(1.0)),
        key(2.84, Flow, reads(-1.0)),
        key(3.02, Flow, sees),
        key(3.20, Flow, sees),
        key(3.46, Flow, wipes(1.0)),
        key(3.57, Flow, wipes(-1.0)),
        key(3.68, Flow, wipes(1.0)),
        key(3.79, Flow, wipes(-1.0)),
        key(3.96, Flow, pen(-0.12, 1.84)),
        key(4.06, Flow, pen(-0.28, 1.76)),
        key(4.18, Out, pen(-0.12, 1.58)),
        key(4.52, Flow, straight(0.0)),
        key(4.66, Flow, straight(1.0)),
        key(4.82, Flow, straight(1.0)),
        key(5.14, Flow, base.with(|p| p.root_yaw = -40.0)),
    ]);
    let step = |foot: usize, at, off: Vec3, yaw: f32| {
        let side = if foot == 0 { 1.0 } else { -1.0 };
        let to = Quat::from_rotation_y(ROUND.to_radians()) * (v(0.12 * side, 0.0, 0.03) + off);
        Step { foot, at, long: 0.20, to, yaw: yaw + 10.0 * side, high: 0.05 }
    };
    let steps = vec![
        step(1, 0.06, Vec3::ZERO, ROUND),
        step(0, 0.26, Vec3::ZERO, ROUND),
        step(1, 1.86, BACK, ROUND),
        step(0, 2.04, BACK, ROUND),
        step(0, 3.18, Vec3::ZERO, ROUND),
        step(1, 3.32, Vec3::ZERO, ROUND),
        step(1, 4.26, Vec3::ZERO, -56.0),
        step(0, 4.42, Vec3::ZERO, -56.0),
    ];
    Score { long: 5.14, faces: 0.0, turns: (0.05, 0.45), keys, steps }
});

/// The putter hangs from her hand as a plumb line. It has to be quite still first. Then the world is crooked, not she.
static LEVEL: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    const ROUND: f32 = -24.0;
    let base = hold_club().with(|p| {
        p.root_yaw = ROUND;
        p.hands[1].at.x -= 0.03;
    });
    let kneels = base.with(|p| {
        p.hips = v(0.0, -0.43, -0.06);
        p.chest = v(0.0, 6.0, 0.0);
        p.feet[1].heel = 58.0;
        p.hands[1] = Hand {
            at: v(-0.20, 0.72, 0.18),
            palm: v(0.1, -1.0, 0.0),
            fingers: v(0.2, -0.2, 1.0),
            curl: 0.3,
            elbow: v(-0.6, 0.0, 0.0),
            ..default()
        };
    });
    let hangs = |swing: f32, tilt: f32| {
        kneels.with(|p| {
            p.grip = v(0.15, 1.18, 0.49);
            p.shaft = v(swing, -1.0, 0.0);
            p.club_face = v(1.0, 0.0, 0.0);
            p.baton = 1.0;
            p.hands[0].elbow = v(-0.3, -0.7, 0.0);
            p.tilt = tilt;
            p.chest.z = tilt * 0.35;
            p.look = v(0.0, -0.05, 1.0);
            // One eye is shut for it.
            p.face = face(&[(0, 1.0), (FROWN, 0.2)]);
        })
    };
    // That much!
    let knows = hangs(0.0, 0.0).with(|p| {
        p.chest = v(0.0, -4.0, 0.0);
        p.hands[1] = Hand {
            at: v(-0.34, 1.12, 0.30),
            palm: v(0.3, 0.0, 1.0),
            fingers: v(-0.05, 1.0, 0.05),
            curl: 1.35,
            point: 1.0,
            elbow: v(-0.5, -0.2, 0.0),
            ..default()
        };
        p.look = v(-0.55, 0.05, 0.9);
        p.face = face(&[(LAUGH, 0.8), (JAW, 0.4), (BROWS, 0.9)]);
    });
    let straight = |near: f32| {
        base.with(|p| {
            glasses(p, 1, near);
            p.baton = 1.0;
            p.look = v(0.0, -0.04 * near, 1.0);
            p.face = face(&[(0, 0.5 * near), (1, 0.5 * near)]);
        })
    };
    let mut keys = vec![key(0.0, Flow, base), key(0.62, Flow, hangs(0.30, 0.0))];
    for (i, swing) in [-0.26, 0.20, -0.14, 0.08, -0.03].into_iter().enumerate() {
        keys.push(key(0.92 + 0.26 * i as f32, Flow, hangs(swing, 0.0)));
    }
    keys.extend([
        key(2.20, Flow, hangs(0.0, 0.0)),
        key(2.56, Flow, hangs(0.0, 0.0)),
        key(2.94, Flow, hangs(0.0, 17.0)),
        key(3.24, Flow, hangs(0.0, 17.0)),
        key(3.50, Out, knows),
        key(3.90, Flow, knows),
        key(4.26, Flow, between(&knows, &straight(0.0), 0.6).with(|p| p.hands[0].elbow = v(0.5, 0.0, 0.0))),
        key(4.50, Flow, straight(0.0)),
        key(4.64, Flow, straight(1.0)),
        key(4.80, Flow, straight(1.0)),
        key(5.10, Flow, base),
    ]);
    let to = |at: Vec3| Quat::from_rotation_y(ROUND.to_radians()) * at;
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(0, 0.04, 0.24, to(v(0.13, 0.0, 0.20)), ROUND + 8.0, 0.05),
        step(1, 0.20, 0.34, to(v(-0.12, 0.0, -0.40)), ROUND, 0.05),
        step(1, 3.98, 0.34, to(v(-0.12, 0.0, 0.02)), ROUND - 10.0, 0.05),
        step(0, 4.26, 0.24, to(v(0.12, 0.0, 0.04)), ROUND + 10.0, 0.04),
    ];
    Score { long: 5.10, faces: 0.0, turns: (0.0, 0.40), keys, steps }
});

/// Nobody plays, so the driver stands on the palm of her hand. It never falls: she knows how that works.
static BALANCE: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    const ROUND: f32 = -62.0;
    const PALM: Vec3 = Vec3::new(-0.12, 1.12, 0.47);
    let base = hold_club().with(|p| {
        p.root_yaw = ROUND;
        p.hands[1].at.x -= 0.03;
    });
    let lifts = |up: f32| {
        base.with(|p| {
            p.grip = v(0.24, 1.0, 0.36).lerp(PALM + Vec3::Y * 0.03, up);
            p.shaft = v(0.12, -0.2, 1.0).lerp(v(0.0, 1.0, 0.10), up);
            p.baton = up;
            p.hands[0].elbow = v(1.4, 0.2, 0.0);
            p.hands[1] = Hand {
                at: v(-0.30, 1.0, 0.32).lerp(PALM - Vec3::Y * 0.01, up),
                palm: v(0.0, 1.0, 0.0),
                fingers: v(0.1, 0.0, 1.0),
                curl: 0.1,
                elbow: v(-1.1, 0.1, 0.0),
                ..default()
            };
            p.look = v(0.0, -0.1 + 0.5 * up, 1.0);
        })
    };
    // The club leans, and she goes after it. `x` metres to the side.
    let stands = |x: f32, lean: f32, glad: f32| {
        lifts(1.0).with(|p| {
            p.root.x = x;
            p.shaft = v(lean, 1.0, 0.04);
            p.hips = v(-0.3 * lean, -0.03 - 0.10 * lean.abs(), 0.0);
            p.chest = v(0.0, -5.0, -20.0 * lean);
            p.hands[0] = Hand {
                at: v(0.50, 1.26 + 0.5 * lean, 0.22),
                palm: v(0.1, -1.0, 0.0),
                fingers: v(0.9, 0.15, 0.4),
                curl: 0.1,
                elbow: v(0.4, 0.0, 0.0),
                ..default()
            };
            p.look = v(lean * 0.8, 0.70, 0.72);
            p.face = face(&[(BROWS, 0.4), (SMILE, 0.6 * glad), (JAW, 1.6 * lean.abs())]);
        })
    };
    let straight = |near: f32| {
        stands(0.0, 0.0, 1.0).with(|p| {
            glasses(p, 0, near);
            p.look = v(0.0, 0.03, 1.0);
            p.face = face(&[(SMIRK, 0.8), (0, 0.4 * near), (1, 0.4 * near)]);
        })
    };
    let mut keys = vec![
        key(0.0, Flow, base.with(|p| p.root_yaw = 0.0)),
        key(0.60, Flow, lifts(0.0)),
        key(1.20, Flow, lifts(1.0)),
        key(1.60, Flow, stands(0.0, 0.0, 0.0)),
    ];
    let goes = [
        (2.10, 0.05, 0.05),
        (2.60, 0.06, -0.05),
        (3.10, 0.0, -0.10),
        (3.45, -0.02, -0.26),
        (3.75, -0.24, -0.10),
        (4.05, -0.26, 0.10),
    ];
    keys.extend(goes.map(|(at, x, lean)| key(at, Flow, stands(x, lean, 0.4))));
    keys.extend([
        key(4.40, Flow, stands(-0.10, 0.06, 0.8)),
        key(4.80, Flow, stands(0.0, 0.0, 1.0)),
        key(
            5.04,
            Flow,
            stands(0.0, 0.0, 1.0).with(|p| p.hands[0] = Hand { at: v(0.44, 1.42, 0.38), chin: 0.0, ..straight(0.0).hands[0] }),
        ),
        key(5.30, Flow, straight(0.0)),
        key(5.44, Flow, straight(1.0)),
        key(5.62, Flow, straight(1.0)),
        key(6.05, Flow, stands(0.0, 0.0, 1.0)),
        key(6.45, Flow, lifts(1.0)),
        key(7.05, Flow, lifts(0.0)),
        key(7.55, Flow, base),
    ]);
    let to = |at: Vec3| Quat::from_rotation_y(ROUND.to_radians()) * at;
    let mut steps = round_to(ROUND);
    for (foot, at, x) in [(1usize, 3.46, -0.38), (0, 3.62, -0.12), (0, 4.20, 0.12), (1, 4.38, -0.12)] {
        let yaw = ROUND + if foot == 0 { 10.0 } else { -10.0 };
        steps.push(Step { foot, at, long: 0.18, to: to(v(x, 0.0, 0.03)), yaw, high: 0.05 });
    }
    Score { long: 7.55, faces: 0.0, turns: (0.05, 0.60), keys, steps }
});

/// A picture between thumbs and forefingers, and her eye in the middle of it. The club leans on her hip.
static FRAMING: LazyLock<Score> = LazyLock::new(|| {
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let hand = |at, palm, fingers| Hand { at, palm, fingers, curl: 1.2, point: 2.0, ..default() };
    // To whoever plays: from behind nobody would see the frame.
    const ROUND: f32 = -72.0;
    let base = poses().with(|p| {
        p.root_yaw = ROUND;
        p.look = v(0.0, 0.0, 1.0);
        p.hands[1].at.x -= 0.07;
    });
    let sets = base.with(|p| {
        leans(p, -0.068);
        p.face = face(&[(SMIRK, 0.4)]);
    });
    let frames = |x: f32, near: f32| {
        base.with(|p| {
            leans(p, -0.068);
            p.hands[0] = hand(v(0.055, 1.50, 0.44), v(0.0, 0.0, -1.0), v(-1.0, 0.05, 0.1));
            p.hands[1] = hand(v(-0.150, 1.63, 0.44), v(0.0, 0.0, 1.0), v(1.0, -0.05, 0.1));
            p.hands[0].elbow = v(0.4, -0.2, 0.0);
            p.hands[1].elbow = v(-0.8, 1.0, 0.0);
            let turn = Quat::from_rotation_y((12.0 * x).to_radians());
            for h in &mut p.hands {
                h.at.z -= 0.07 * near;
                (h.at, h.palm, h.fingers) = (turn * h.at, turn * h.palm, turn * h.fingers);
            }
            p.chest = v(10.0 * x, -3.0 + 4.0 * near, 4.0 * x);
            p.look = turn * v(0.0, 0.02, 1.0);
            p.tilt = 5.0 * near;
            // One eye is shut for it.
            p.face = face(&[(0, 1.0), (SMIRK, 0.5), (BROWS, 0.3 * near)]);
        })
    };
    let takes = base.with(|p| {
        leans(p, -0.068);
        p.hands[0].lock = 1.0;
        p.face = face(&[(SMILE, 0.8), (BROWS, 0.6)]);
    });
    let glad = on_hip(poses()).with(|p| {
        p.root_yaw = ROUND;
        p.face = face(&[(SMILE, 1.0), (1, 1.0), (SMIRK, 0.3)]);
    });
    let keys = vec![
        key(0.0, Flow, hold_club().with(|p| p.look = v(0.5, 0.0, 0.9))),
        key(0.52, Flow, sets.with(|p| p.hands[0].lock = 1.0)),
        key(0.66, Flow, sets),
        key(1.06, Flow, frames(0.0, 0.0)),
        key(1.36, Flow, frames(1.0, 0.0)),
        key(1.72, Flow, frames(-0.5, 0.0)),
        key(1.98, Flow, frames(0.1, 0.3)),
        key(2.16, Flow, frames(0.1, 1.0)),
        key(2.40, Flow, frames(0.1, 1.0)),
        key(2.76, Flow, takes),
        key(3.22, Flow, glad),
        key(3.60, Flow, glad),
    ];
    let mut steps = vec![];
    for (i, (foot, at)) in [(1usize, 0.04), (0, 0.22), (1, 0.42), (0, 0.60)].into_iter().enumerate() {
        let yaw = if i < 2 { ROUND * 0.5 } else { ROUND };
        let (side, ahead) = if foot == 0 { (1.0, 0.14) } else { (-1.0, 0.05) };
        let to = Quat::from_rotation_y(yaw.to_radians()) * v(0.13 * side, 0.0, ahead);
        steps.push(Step { foot, at, long: 0.20, to, yaw: yaw + 16.0 * side, high: 0.05 });
    }
    Score { long: 3.60, faces: 0.0, turns: (0.0, 0.1), keys, steps }
});

/// Turned to the one who comes from the side of the free hand.
const PAL: f32 = -48.0;

/// A place, or a way, seen by somebody who looks into the camera, for a body that is turned to a friend.
fn to_pal(at: Vec3) -> Vec3 {
    Quat::from_rotation_y(-PAL.to_radians()) * at
}

fn meets(hand: impl Fn(f32, f32) -> Hand, glad: Pose) -> Vec<Key> {
    use super::pals::MEETS;
    use Pace::*;
    let key = |at, pace, pose| Key { at, pace, pose };
    let base = hold_club().with(|p| p.face = face(&[(SMILE, 0.9), (BROWS, 0.3)]));
    let sees = base.with(|p| {
        p.root_yaw = -14.0;
        p.look = v(-0.85, 0.05, 0.5);
        p.hands[1] = Hand { at: v(-0.42, 1.0, 0.22), palm: v(0.8, -0.6, 0.0), fingers: v(-0.1, -0.5, 0.85), ..p.hands[1] };
        p.face = face(&[(SMILE, 1.0), (BROWS, 0.9), (SURPRISE, 0.2)]);
    });
    let turned = base.with(|p| {
        p.root_yaw = PAL;
        p.look = v(0.0, 0.05, 1.0);
        p.face = face(&[(LAUGH, 0.7), (BROWS, 0.5)]);
    });
    // How far the hand has come, and what follows when it is there.
    let reach = |k: f32, up: f32| {
        turned.with(|p| {
            p.hands[1] = hand(k, up);
            p.chest = v(-12.0 + 24.0 * k, -4.0 + 9.0 * k, 0.0);
            p.hips.y = 0.01 * k;
        })
    };
    let hit = reach(1.0, 0.0);
    // Round the body on the way down.
    let aside = glad.with(|p| {
        p.root_yaw = PAL * 0.7;
        p.hands[1].at = v(-0.44, 1.08, 0.26);
        p.hands[1].elbow = v(-0.8, 0.2, 0.0);
    });
    // Arms that are still up from the joy come down outside.
    let down = base.with(|p| {
        p.hands[1] = Hand { at: v(-0.52, 1.26, 0.28), palm: v(0.3, -0.95, 0.0), fingers: v(-0.3, 0.1, 0.95), ..p.hands[1] };
    });
    vec![
        key(0.0, Flow, down),
        key(0.36, Flow, sees),
        key(MEETS - 0.94, Flow, turned),
        key(MEETS - 0.32, Flow, reach(0.0, 1.0)),
        key(MEETS, Flow, hit),
        key(MEETS + super::pals::STAYS, Flow, hit),
        key(MEETS + 0.32, Flow, reach(0.3, 0.6).with(|p| p.face = glad.face)),
        key(MEETS + 0.60, Flow, aside),
        key(MEETS + 0.84, Flow, glad),
        key(super::pals::LONG, Flow, glad),
    ]
}

fn pal_steps() -> Vec<Step> {
    use super::pals::MEETS;
    let to = |x: f32, z: f32| Quat::from_rotation_y(PAL.to_radians()) * v(x, 0.0, z);
    let step = |foot, at, to, yaw| Step { foot, at, long: 0.24, to, yaw, high: 0.05 };
    vec![
        step(1, MEETS - 1.30, to(-0.15, 0.02), PAL - 12.0),
        step(0, MEETS - 1.08, to(0.15, 0.10), PAL + 14.0),
        step(0, MEETS + 0.39, v(0.15, 0.0, 0.08), -20.0 + 14.0),
        step(1, MEETS + 0.56, v(-0.15, 0.0, 0.06), -20.0 - 12.0),
    ]
}

/// Both beside each other at the end, and into the camera.
fn beside_pal(f: &[(usize, f32)]) -> Pose {
    hold_club().with(|p| {
        p.root_yaw = -20.0;
        p.look = v(0.25, 0.04, 1.0);
        p.face = face(f);
    })
}

/// The golfer's side of a high five, and of two fists that meet.
pub static FIVE: LazyLock<Score> = LazyLock::new(|| {
    let hand = |k: f32, up: f32| Hand {
        at: to_pal(v(-0.30 - 0.15 * k, 1.50 + 0.10 * up, -0.20 + 0.16 * k)),
        palm: to_pal(v(-1.0, 0.0, 0.0)),
        fingers: to_pal(v(-0.12, 1.0, 0.0)),
        curl: 0.05,
        ..default()
    };
    let keys = meets(hand, beside_pal(&[(LAUGH, 0.8), (SMILE, 0.5), (BROWS, 0.4)]));
    Score { long: super::pals::LONG, faces: CAMERA, turns: (0.0, 0.3), keys, steps: pal_steps() }
});

pub static BUMP: LazyLock<Score> = LazyLock::new(|| {
    let hand = |k: f32, _: f32| Hand {
        at: to_pal(v(-0.24 - 0.19 * k, 1.12 + 0.10 * k, -0.27 + 0.10 * k)),
        elbow: v(-0.8, 0.1, 0.0),
        palm: to_pal(v(0.0, -0.4, 0.9)),
        fingers: to_pal(v(-1.0, 0.0, 0.0)),
        curl: 1.4,
        ..default()
    };
    let keys = meets(hand, beside_pal(&[(SMIRK, 0.8), (SMILE, 0.8)]));
    Score { long: super::pals::LONG, faces: CAMERA, turns: (0.0, 0.3), keys, steps: pal_steps() }
});
