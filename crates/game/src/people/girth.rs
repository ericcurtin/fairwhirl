// SPDX-License-Identifier: Apache-2.0
//! How far a spectator's body and clothes reach, so that folded arms lie on a belly and not in it.

use super::{
    body::{Part, air},
    moves::stand,
    rig::{Pose, Skeleton},
};
use bevy::prelude::*;

/// Metres from the middle, for somebody of the usual size.
#[derive(Clone, Copy, Debug)]
pub struct Girth {
    /// Chest and belly, and from the belly down.
    pub front: f32,
    pub lap: f32,
    /// At the belt, and below it.
    pub side: f32,
    pub skirt: f32,
    pub back: f32,
    /// Height of the brow, and how far it or the brim of a hat stands out.
    pub brow: f32,
    pub brim: f32,
    /// Half the width of the head with its hair.
    pub ear: f32,
    /// How far each hand reaches from the wrist, every way.
    hands: [[Vec3; 26]; 2],
    /// How thick the forearms are with their sleeves.
    sleeve: f32,
}

impl Default for Girth {
    fn default() -> Self {
        Self {
            front: 0.20,
            lap: 0.18,
            side: 0.17,
            skirt: 0.19,
            back: 0.12,
            brow: 1.72,
            brim: 0.22,
            ear: 0.13,
            hands: [[Vec3::ZERO; 26]; 2],
            sleeve: 0.05,
        }
    }
}

impl Girth {
    /// Measures somebody whose skin is known. `bones` holds name, parent and place at rest.
    pub fn new(skel: &Skeleton, skin: &[(Vec3, usize)], bones: &[(String, Option<usize>, Transform)]) -> Self {
        let s = skel.solve(&stand(), [0.0; 2], default());
        let k = skel.size;
        let most = |parts: &[&str], out: Vec3, from: &[Vec3]| {
            let far = |p: &Vec3| {
                let at = |i: i32| (*p + out * i as f32 * 0.01) * k;
                (5..45).rfind(|i| air(skel.tubes(), &s.placed, parts, std::iter::once((at(*i), 0.0))) < 0.0)
            };
            from.iter().filter_map(far).max().map(|i| i as f32 * 0.01 + 0.005)
        };
        let row = |across: Vec3, low: f32, high: f32| -> Vec<Vec3> {
            (0..15).map(|i| Vec3::Y * (low + (high - low) * (i / 3) as f32 / 4.0) + across * (i % 3 - 1) as f32).collect()
        };
        let trunk = ["chest", "waist", "hips"];
        let legs = ["hips", "thigh"];
        let or = Self::default();
        let find = |name: &str| bones.iter().position(|b| b.0 == name);
        let rest = |i: usize| {
            let (mut p, mut up) = (Vec3::ZERO, Some(i));
            while let Some(b) = up {
                p = bones[b].2.transform_point(p);
                up = bones[b].1;
            }
            p
        };
        let sleeve = |(l, h): (usize, usize)| {
            let (from, to) = (rest(l), rest(h));
            let off = |p: Vec3| (p - from).reject_from((to - from).normalize_or(Vec3::Y)).length() / k;
            skin.iter().filter(|s| s.1 == l && (s.0 - from).dot(to - from) > 0.0).map(|s| off(s.0)).fold(0.0, f32::max)
        };
        let head =
            skel.tubes().iter().zip(&s.placed).find(|(t, _)| t.name == "head").and_then(|(_, at)| Some(at.as_ref()?.0 / k));
        let brow = head.map_or(or.brow, |p| p.y + 0.09);
        let hat = row(Vec3::X * 0.05, brow - 0.03, brow + 0.04);
        Self {
            front: most(&trunk, Vec3::Z, &row(Vec3::X * 0.10, 1.04, 1.22)).unwrap_or(or.front),
            lap: most(&["waist", "hips", "thigh"], Vec3::Z, &row(Vec3::X * 0.08, 0.80, 1.04)).unwrap_or(or.lap),
            side: most(&trunk, Vec3::X, &row(Vec3::Z * 0.05, 0.95, 1.03)).unwrap_or(or.side),
            skirt: most(&legs, Vec3::X, &row(Vec3::Z * 0.06, 0.74, 0.98)).unwrap_or(or.skirt),
            back: most(&trunk, Vec3::NEG_Z, &row(Vec3::X * 0.06, 0.86, 1.05)).unwrap_or(or.back),
            brow,
            brim: most(&["head", "hair"], Vec3::Z, &hat).unwrap_or(or.brim),
            ear: most(&["head", "hair"], Vec3::X, &row(Vec3::Z * 0.05, brow - 0.14, brow + 0.06)).unwrap_or(or.ear),
            hands: ["hand_l", "hand_r"].map(|name| {
                let Some(i) = find(name) else { return [Vec3::ZERO; 26] };
                let wrist = rest(i);
                let ways =
                    (0..27).filter(|n| *n != 13).map(|n| Vec3::new((n % 3) as f32, (n / 3 % 3) as f32, (n / 9) as f32) - 1.0);
                let mut out = [Vec3::ZERO; 26];
                for (o, way) in out.iter_mut().zip(ways) {
                    let mine = skin.iter().filter(|s| s.1 == i).map(|s| s.0 - wrist);
                    *o = mine.max_by(|a, b| a.dot(way).total_cmp(&b.dot(way))).unwrap_or_default();
                }
                out
            }),
            sleeve: find("lowerarm_l").zip(find("hand_l")).map_or(or.sleeve, sleeve).clamp(0.035, 0.09),
        }
    }

    /// A step towards what somebody wants to do. The hands go round the body, not through it.
    pub fn step(&self, skel: &Skeleton, now: Option<&Pose>, want: &Pose, rate: f32, dt: f32) -> Pose {
        let mut to = *want;
        let Some(now) = now else {
            self.clear(skel, &mut to);
            return to;
        };
        let many = (dt * rate / 0.16).ceil().clamp(1.0, 4.0);
        let mut p = *now;
        for _ in 0..many as usize {
            for i in 0..2 {
                to.hands[i].at = self.way(i, p.hands[i].at, want.hands[i].at);
            }
            p = p.follow(&to, rate, dt / many);
            self.clear(skel, &mut p);
        }
        p
    }

    /// Moves hands and elbows out until no arm is in the body or the head.
    fn clear(&self, skel: &Skeleton, p: &mut Pose) {
        let k = skel.size;
        for _ in 0..8 {
            let s = skel.solve(p, [0.0; 2], default());
            let mut done = true;
            for side in 0..2 {
                let Some((elbow, _)) =
                    skel.tubes().iter().zip(&s.placed).find(|(t, _)| t.part == Part::Arm(side, 1)).and_then(|x| *x.1)
                else {
                    continue;
                };
                let palm = s.palms[side];
                let wrist: Vec3 = palm.translation.into();
                let arm = [0.05, 0.25, 0.5, 0.75, 1.0].map(|t| (elbow.lerp(wrist, t), self.sleeve * k, t));
                let hand = self.hands[side].map(|q| (wrist + palm.transform_vector3(q), 0.008, 1.0));
                let mut worst = (0.004, Vec3::ZERO, 1.0);
                for (t, at) in skel.tubes().iter().zip(&s.placed) {
                    let (Part::Bone(_), Some((pos, turn))) = (t.part, at) else { continue };
                    for (q, thick, share) in arm.into_iter().chain(hand) {
                        if let Some((deep, out)) = t.depth(turn.inverse() * (q - *pos), thick)
                            && deep > worst.0
                        {
                            worst = (deep, *turn * out, share);
                        }
                    }
                }
                let (deep, out, share) = worst;
                if out == Vec3::ZERO {
                    continue;
                }
                done = false;
                let h = &mut p.hands[side];
                h.at += out * deep * share / k * 1.1;
                h.elbow = (h.elbow + out * deep * (1.0 - share) * 12.0).clamp_length_max(2.5);
            }
            if done {
                break;
            }
        }
    }

    /// Where a hand goes first on its way.
    fn way(&self, i: usize, at: Vec3, goal: Vec3) -> Vec3 {
        let own = if i == 0 { 1.0 } else { -1.0 };
        let wide = self.side.max(self.skirt) + 0.10;
        let low = at.y.min(goal.y);
        // Round the side to the back or the front.
        if (at.z < -0.02 && goal.z > 0.05 || at.z > 0.05 && goal.z < -0.02) && low < 1.35 && at.x * own < wide {
            return Vec3::new(own * (wide + 0.12), at.y.min(1.2), 0.0);
        }
        if goal.z < -0.02 && goal.y < 1.35 && at.z > -self.back - 0.06 {
            return Vec3::new(own * (wide + 0.02), goal.y, -self.back - 0.14);
        }
        // Up and down before the chest, not inside it.
        if low < 1.25 && at.y.max(goal.y) > 1.42 && (at.y - 1.32).abs() > 0.08 && (goal.y - at.y).abs() > 0.2 {
            let near = at.xz().distance(Vec2::new(own * 0.34, 0.32)) < 0.12;
            if !near && (at.y < 1.25) != (goal.y < 1.25) {
                return Vec3::new(own * 0.34, at.y.clamp(1.0, 1.6), 0.32);
            }
        }
        goal
    }
}

/// Points all over a skin whose corners are far apart, each with the bone it follows.
pub fn fill(skin: &[(Vec3, usize)], faces: impl Iterator<Item = [usize; 3]>) -> Vec<(Vec3, usize)> {
    let mut out = skin.to_vec();
    for f in faces {
        let [a, b, c] = f.map(|i| skin[i]);
        let long = a.0.distance(b.0).max(b.0.distance(c.0)).max(c.0.distance(a.0));
        let n = (long / 0.02).ceil().clamp(1.0, 12.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let w = 1.0 - u - v;
                let bone = if u >= v && u >= w {
                    a.1
                } else if v >= w {
                    b.1
                } else {
                    c.1
                };
                out.push((a.0 * u + b.0 * v + c.0 * w, bone));
            }
        }
    }
    out
}
