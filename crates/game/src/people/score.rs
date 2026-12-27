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

/// A foot goes to another place, seen from where the move began with the camera ahead. Off the ground it waits there for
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
    /// Seconds in which somebody turns to the camera.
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
        let t = match (i.checked_sub(1).map(|i| &self.keys[i]), self.keys.get(i)) {
            (Some(a), Some(b)) => a.at + (b.at - a.at) * b.pace.of((t - a.at) / (b.at - a.at)),
            _ => t,
        };
        play(&near, t)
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
        let start = from.root.with_y(0.0);
        let turned = smooth((t - self.turns.0) / (self.turns.1 - self.turns.0));
        p.root = start + round(CAMERA) * p.root;
        p.root_yaw = from.root_yaw + (CAMERA + p.root_yaw - from.root_yaw) * turned;
        for s in 0..2 {
            let (at, yaw, heel) = self.foot(s, t, from);
            let own = p.feet[s].heel;
            p.feet[s] = Foot { at: round(-p.root_yaw) * (at - p.root), yaw: yaw - p.root_yaw, heel: heel + own };
        }
        (p, 1.5 + 32.0 * smooth(t / 0.45))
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
            at = at.lerp(start + round(CAMERA) * step.to, k) + Vec3::Y * step.high * (u * PI).sin();
            yaw += (CAMERA + step.yaw - yaw) * k;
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

/// Where a body bends, metres up.
const WAIST: f32 = 1.08;

/// The move for what somebody feels, if it is written this way. `n` picks one of several.
pub fn of(style: SwingStyle, f: Feeling, n: u32) -> Option<&'static Score> {
    match (style, f) {
        (SwingStyle::SlapShot, Feeling::Thrilled) if n % 3 == 2 => Some(&RIFF),
        _ => None,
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
            p.hands[1].at += v(0.02 * k, 0.13 + 0.07 * k, 0.02);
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
        p.look = v(-0.75, 0.12, 0.8);
        p.face = face(&[(1, 1.0), (SMILE, 0.5), (JAW, 0.2), (BROWS, 0.9)]);
    });
    let caught = base.with(|p| {
        p.hips.y = -0.03;
        p.chest = v(-4.0, -4.0, 0.0);
        p.look = v(-0.75, 0.05, 0.8);
        p.hands[1] = Hand { curl: 0.5, ..hand(v(-0.42, 1.08, 0.26), v(0.6, -0.6, 0.0), v(0.0, 0.2, 1.0)) };
        p.face = face(&[(SURPRISE, 0.55), (BROWS, 1.0), (FROWN, 0.25)]);
    });
    // As if nothing had been.
    let coughs = base.with(|p| {
        p.chest = v(0.0, 7.0, 0.0);
        p.look = v(-0.1, -0.10, 1.0);
        p.hands[1] = Hand { elbow: v(-0.6, 0.0, 0.0), ..fist(v(-0.03, 1.47, 0.41), v(0.8, 0.5, 0.1)) };
        p.face = face(&[(SMIRK, 0.5), (0, 0.7), (1, 0.7)]);
    });
    let done = base.with(|p| {
        p.look = v(0.0, 0.0, 1.0);
        p.face = face(&[(SMIRK, 1.0), (SMILE, 0.4)]);
    });
    keys.extend([
        plays(beat(3.55), Flow, low),
        plays(beat(3.82), Flow, falls.with(|p| p.hips.y = 0.05)),
        plays(beat(4.05), Out, air),
        plays(beat(4.2), Flow, air),
        plays(beat(4.55), Flow, falls.with(|p| p.hips.y = 0.02)),
        plays(beat(4.80), Flow, lands),
        plays(
            beat(5.06),
            Flow,
            lands.with(|p| p.hands[1] = hand(v(-0.50, 1.10, 0.46), past.hands[1].palm, past.hands[1].fingers)),
        ),
        plays(beat(5.50), Flow, ends.with(|p| p.hands[1] = round.hands[1])),
        plays(beat(6.00), Out, ends),
        plays(beat(6.7), Flow, stays),
        plays(beat(7.0), Out, peeks),
        plays(beat(7.7), Flow, peeks),
        key(beat(8.3), Flow, caught),
        key(beat(8.9), Flow, caught),
        key(beat(9.6), Out, coughs),
        key(beat(10.0), Flow, coughs),
        key(beat(10.8), Flow, done),
    ]);
    let step = |foot, at, long, to, yaw, high| Step { foot, at, long, to, yaw, high };
    let steps = vec![
        step(1, 0.44, 0.22, v(-0.29, 0.0, 0.0), -22.0, 0.07),
        step(0, 0.60, 0.22, v(0.29, 0.0, 0.10), 22.0, 0.07),
        // The kick, and a hop under it.
        step(1, beat(2.1), 0.18, v(-0.18, 0.13, 0.50), 0.0, 0.02),
        step(0, beat(2.5), 0.15, v(0.20, 0.0, 0.14), 14.0, 0.06),
        step(1, beat(2.5), 0.15, v(-0.18, 0.18, 0.66), 0.0, 0.0),
        step(1, beat(2.88), 0.11, v(-0.18, 0.12, 0.48), 0.0, 0.0),
        step(0, beat(3.02), 0.15, v(0.24, 0.0, 0.12), 16.0, 0.06),
        step(1, beat(3.25), 0.16, v(-0.29, 0.0, 0.02), -18.0, 0.02),
        // The leap.
        step(0, beat(3.75), 0.36, v(0.42, 0.0, 0.10), 26.0, 0.30),
        step(1, beat(3.75), 0.36, v(-0.42, 0.0, 0.02), -26.0, 0.30),
        step(1, beat(7.85), 0.24, v(-0.17, 0.0, 0.08), -14.0, 0.05),
        step(0, beat(8.35), 0.24, v(0.17, 0.0, 0.10), 14.0, 0.05),
    ];
    Score { long: beat(10.8), turns: (0.30, 0.80), keys, steps }
});
