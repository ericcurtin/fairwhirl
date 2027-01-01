// SPDX-License-Identifier: Apache-2.0
//! What a golfer and the caddie do together: he comes over after a great shot, and two hands meet in one place.

use super::{
    gallery,
    moves::*,
    rig::{Hand, Pose, Skeleton, Solved, play},
    score::{self, CAMERA, Score},
};
use bevy::prelude::*;
use fairwhirl_content::{HoleMap, golfers::SwingStyle};
use fairwhirl_core::{Ground, Surface};

/// How they meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meet {
    /// High five.
    Five,
    /// Fist to fist.
    Bump,
}

impl Meet {
    pub const ALL: [Meet; 2] = [Meet::Five, Meet::Bump];

    /// The `n`th time with somebody of this size. A hand up high is too far for the smallest.
    pub fn of(n: u32, size: f32) -> Self {
        if size < LOW { Meet::Bump } else { Self::ALL[n as usize % 2] }
    }

    pub fn golfer(self) -> &'static Score {
        match self {
            Meet::Five => &score::FIVE,
            Meet::Bump => &score::BUMP,
        }
    }

    /// From the middle of the palm to where the other hand is, metres.
    fn deep(self, h: &Hand) -> Vec3 {
        match self {
            Meet::Five => h.palm.normalize_or_zero() * 0.024,
            Meet::Bump => h.fingers.normalize_or_zero() * 0.040,
        }
    }
}

/// Whoever is smaller than this only meets fist to fist.
pub const LOW: f32 = 0.86;
/// And whoever is smaller than this has a measure of her own.
const TINY: f32 = 0.75;

/// Seconds until he is there, until the hands meet and for how long they stay, and until all of it is over.
pub const THERE: f32 = 1.40;
pub const MEETS: f32 = 1.91;
pub const STAYS: f32 = 0.14;
pub const LONG: f32 = 3.15;
/// How far before him his hand is then, and metres from the golfer to where he comes from.
const REACH: [f32; 2] = [0.44, 0.50];
const FROM: f32 = 3.60;
/// He is a little turned to the camera.
const OPEN: f32 = 0.30;

/// Two people who meet: where the golfer is, the way to the other one and to the camera, and where the hands come together.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub how: Meet,
    pub t: f32,
    pub at: Vec3,
    pub to: Vec3,
    pub front: Vec3,
    pub hands: Vec3,
}

/// Whoever is tall looks down to the caddie, until both turn to the camera. `size` is the golfer's.
pub fn eye_to_eye(p: &mut Pose, size: f32, t: f32) {
    let k = smooth((t - 0.4) / 0.4) * smooth((MEETS + 0.6 - t) / 0.3);
    p.look.y -= ((size - 0.94) * 2.0).clamp(0.0, 0.4) * k;
}

/// Where a hand touches the other one, in the frame of its body.
pub fn touch(how: Meet, skel: &Skeleton, s: &Solved, side: usize) -> Vec3 {
    let (fingers, palm, wrist, long) = skel.held(s, side);
    wrist + if how == Meet::Five { fingers * long * 0.74 + palm * 0.024 } else { fingers * (long + 0.015) }
}

/// The same for somebody in a pose, in their own measure and metres.
fn touches(how: Meet, skel: &Skeleton, p: &Pose) -> Vec3 {
    let s = skel.solve(p, [0.0; 2], [Vec2::ZERO; 2]);
    p.root * skel.size + Quat::from_rotation_y(p.root_yaw.to_radians()) * touch(how, skel, &s, 1)
}

/// Where the hand of a golfer really is as they meet, who stood like `from` when it began.
pub fn hands(how: Meet, style: SwingStyle, skel: &Skeleton, from: &Pose) -> Vec3 {
    touches(how, skel, &how.golfer().at(style, MEETS + STAYS * 0.5, from).0)
}

/// The way to the other one from a golfer who looks into the camera, and to the camera, in the golfer's own measure.
pub fn ways() -> [Vec3; 2] {
    let turn = Quat::from_rotation_y(CAMERA.to_radians());
    [turn * Vec3::NEG_X, turn * Vec3::Z]
}

/// Whether he can come: from there on ground that is nearly level, and dry.
pub fn room(map: &HoleMap, at: Vec3, to: Vec3) -> bool {
    let high = |p: Vec3| map.height(p.x as f64, p.z as f64) as f32;
    (0..6).map(|i| at + to * (FROM * i as f32 / 5.0)).all(|p| {
        !matches!(map.surface(p.x as f64, p.z as f64), Surface::Water | Surface::Sand)
            && (high(p) - high(at)).abs() < 0.22
            && map.leaves(p.with_y(high(p) + 1.0).as_dvec3()) <= 0.0
    })
}

impl Pair {
    /// Where a caddie of some size is, and the way he looks.
    pub fn place(&self, size: f32) -> (Vec3, Vec3) {
        // Each has the hands before the own shoulder.
        let off = (self.hands - self.at).with_y(0.0);
        let side = (off - self.to * off.dot(self.to)) * 2.0;
        (self.at + side + self.to * self.far(size), (self.front * OPEN - self.to).normalize_or(Vec3::Z))
    }

    /// Where the caddie has to aim for his hand to be at `hands`, all in his own measure.
    pub fn aim(&self, hands: Vec3, skel: &Skeleton) -> Vec3 {
        let then = Pair { t: MEETS + STAYS * 0.5, ..*self };
        (0..8).fold(hands, |aim, _| aim + (hands - touches(self.how, skel, &then.caddie(aim, skel.size)) / skel.size) * 0.8)
    }

    /// Metres from the golfer: at an even pace, and slower at last.
    fn far(&self, size: f32) -> f32 {
        let u = (self.t / THERE).clamp(0.0, 1.0);
        let apart = (self.hands - self.at).dot(self.to) + REACH[self.how as usize] * size;
        apart + (FROM - apart) * (1.0 - u) * (1.0 - 0.35 * u) / (1.0 - 0.35 * u * u).max(0.1)
    }

    /// What the caddie does. `hands` is where they meet in his own measure, and `size` is his.
    pub fn caddie(&self, hands: Vec3, size: f32) -> Pose {
        let base = stand().with(|p| {
            p.look = v(0.05, 0.10, 1.0);
            p.face = face(&[(SMILE, 0.9), (BROWS, 0.4)]);
            (p.hands[0].at.x, p.hands[1].at.x) = (0.35, -0.35);
        });
        let base = small(REST, size, base);
        if self.t < THERE {
            // The last step ends with one foot beside the other.
            let all = (FROM - Pair { t: THERE, ..*self }.far(size)) / (gallery::STEP * size);
            let steps = 0.5 - all.fract() + (FROM - self.far(size)) / (gallery::STEP * size);
            return base.with(|p| gallery::walk(p, steps)).with(|p| p.look = base.look);
        }
        // The elbow stays outside his wide bib.
        let hand = |palm, fingers, curl| Hand { palm, fingers, curl, elbow: OUT, ..default() };
        let at = |at: Vec3, h: Hand| base.with(|p| p.hands[1] = Hand { at, ..h });
        let own = |by: [f32; 13], p: Pose| if size < LOW { super::style_b::eased(p, [0.0; 12], by) } else { p };
        let aim = |h: Hand| at(hands - self.how.deep(&h), h);
        let glad = |p: Pose| p.with(|p| p.face = face(&[(LAUGH, 0.9), (JAW, 0.3), (BROWS, 0.6)]));
        let keys = match self.how {
            Meet::Five => {
                let flat = hand(v(0.05, 0.0, 1.0), v(-0.05, 1.0, 0.12), 0.05);
                let hit = glad(aim(flat)).with(|p| {
                    p.chest = v(10.0, 5.0, 0.0);
                    p.hips.y = 0.01;
                });
                // It was a hard one.
                let ouch = |x: f32| {
                    base.with(|p| {
                        p.hands[1] =
                            Hand { at: v(-0.34 + x, 1.14, 0.40), ..hand(v(0.2, -0.9, -0.2), v(0.1 + x * 5.0, -0.15, 1.0), 0.2) };
                        p.look = v(-0.15, -0.35, 1.0);
                        p.chest.y = 7.0;
                        p.face = face(&[(SURPRISE, 0.5), (SMILE, 0.6), (0, 0.6), (1, 0.6)]);
                    })
                };
                vec![
                    (THERE, base),
                    (THERE + 0.11, at(v(-0.48, 1.16, 0.24), hand(v(0.4, -0.8, 0.3), v(-0.2, 0.4, 0.9), 0.1))),
                    (THERE + 0.26, at(v(-0.46, 1.62, 0.24), flat).with(|p| p.chest = v(-8.0, -5.0, 0.0))),
                    (MEETS, hit),
                    (MEETS + STAYS, hit),
                    (MEETS + 0.34, glad(at(v(-0.42, 1.44, 0.40), flat))),
                    (MEETS + 0.58, ouch(0.05)),
                    (MEETS + 0.68, ouch(-0.05)),
                    (MEETS + 0.78, ouch(0.05)),
                    (MEETS + 0.88, ouch(-0.04)),
                    (MEETS + 1.04, glad(at(v(-0.44, 1.0, 0.22), hand(v(0.8, -0.6, 0.0), v(-0.1, -0.5, 0.85), 0.2)))),
                    (LONG, glad(base)),
                ]
            }
            Meet::Bump => {
                let closed = hand(v(0.9, -0.4, 0.0), v(0.05, 0.0, 1.0), 1.4);
                // Somebody small holds the fist low: he goes down a little.
                let hit = aim(closed).with(|p| p.hips.y -= (1.04 - hands.y).clamp(0.0, 0.10) * 0.8);
                // Fingers open on the way back.
                let burst = own(
                    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.042],
                    at(v(-0.36, 1.28, 0.38), Hand { curl: 0.1, fingers: v(-0.1, 0.8, 0.6), ..closed }),
                );
                vec![
                    (THERE, base),
                    (
                        THERE + 0.24,
                        own(
                            [-0.014, 0.041, 0.038, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.107, 0.098, -0.004, 0.0],
                            at(v(-0.42, 1.04, 0.26), closed),
                        ),
                    ),
                    (MEETS, hit),
                    (MEETS + STAYS, hit),
                    (MEETS + 0.40, glad(burst)),
                    (MEETS + 0.62, glad(burst)),
                    (MEETS + 0.90, at(v(-0.44, 1.0, 0.22), hand(v(0.8, -0.6, 0.0), v(-0.1, -0.5, 0.85), 0.2))),
                    (LONG, base),
                ]
            }
        };
        let p = play(&keys, self.t);
        // Both into the camera at the end.
        turned(p, -50.0, (self.t - MEETS - 0.55) / 0.55)
    }
}

/// Turned by some degrees in two small steps, `u` from 0 to 1.
fn turned(mut p: Pose, yaw: f32, u: f32) -> Pose {
    let round = |deg: f32| Quat::from_rotation_y(deg.to_radians());
    let part = |a: f32, b: f32| ((u - a) / (b - a)).clamp(0.0, 1.0);
    p.root_yaw = yaw * smooth(part(0.0, 0.9));
    for (f, k) in p.feet.iter_mut().zip([part(0.40, 1.0), part(0.0, 0.60)]) {
        let lift = Vec3::Y * 0.05 * (k * std::f32::consts::PI).sin();
        f.at = round(-p.root_yaw) * (f.at.lerp(round(yaw) * f.at, smooth(k)) + lift);
        f.yaw += yaw * smooth(k) - p.root_yaw;
    }
    p
}

/// How the smallest caddie stands, with her hands off her hips.
const REST: [f32; 13] = [0.007, 0.014, 0.021, 0.080, -0.099, 0.130, -0.201, -0.160, -0.119, 0.103, 0.461, -0.702, -0.048];

/// A pose for all in the measure of the smallest caddie, who is broad for her height, with both hands alike.
fn small(by: [f32; 13], size: f32, p: Pose) -> Pose {
    let own = |p: Pose| super::style_b::eased(p, [0.0; 12], by);
    if size < TINY { own(own(p).mirror()).mirror() } else { p }
}

/// Where his right elbow goes.
const OUT: Vec3 = Vec3::new(-1.0, 0.25, 0.0);

/// He claps, gives his bag two pats as if it had done it, and puts a thumb up.
pub fn praise(t: f32, bag: bool, size: f32) -> Pose {
    let claps = |t: f32| {
        let p = bystander(Watch::Clap, t, 0.31, Habit::Loose, &default(), v(0.30, 0.02, 1.0)).with(|p| {
            for (h, k) in p.hands.iter_mut().zip([-1.0, 1.0]) {
                (h.at.y, h.at.z, h.elbow) = (1.24, 0.42, v(OUT.x * k, OUT.y, 0.0));
            }
        });
        small([-0.008, 0.005, -0.007, -0.008, 0.032, 0.216, 0.134, 0.090, -0.028, 0.213, 0.163, 0.571, -0.054], size, p)
    };
    if t < 1.0 {
        return claps(t);
    }
    let base = stand().with(|p| {
        p.look = v(0.30, 0.05, 1.0);
        p.face = face(&[(SMILE, 1.0), (BROWS, 0.3)]);
        for (h, k) in p.hands.iter_mut().zip([1.0, -1.0]) {
            h.at.x = 0.34 * k;
        }
    });
    let base = small(REST, size, base);
    let pats = |up: f32| {
        base.with(|p| {
            p.look = v(0.55, -0.30, 0.8);
            p.chest = v(8.0, 3.0 - 20.0 * up, -3.0);
            // On its side, clear of the clubs.
            p.hands[0] = Hand {
                at: v(0.35, 0.86, 0.33) + v(-0.3, 0.5, 0.8) * up,
                palm: v(0.55, 0.0, -0.85),
                fingers: v(0.75, 0.35, 0.45),
                curl: 0.1,
                elbow: v(0.8, 0.0, 0.0),
                ..default()
            };
        })
    };
    let pats = |up: f32| if bag { pats(up) } else { base };
    let thumb = |up: f32| {
        pats(0.0).with(|p| {
            p.look = v(0.12, -0.10 * (1.0 - up), 1.0);
            p.chest = v(-6.0, -2.0 * up, 0.0);
            p.hands[1] = Hand {
                at: v(-0.33, 1.28 + 0.12 * up, 0.36),
                palm: v(0.75, 0.0, -0.65),
                fingers: v(0.65, 0.0, 0.75),
                curl: 1.4,
                point: -1.0,
                elbow: v(-0.5, 0.0, 0.0),
                ..default()
            };
            p.face = face(&[(SMILE, 1.0), (LAUGH, 0.4), (BROWS, 0.8 * up), (0, 0.9 * up)]);
        })
    };
    let keys = [
        (1.0, claps(1.0)),
        (
            1.14,
            small(
                [-0.011, 0.009, 0.006, 0.071, 0.020, -0.099, 0.039, -0.144, 0.078, -0.659, 0.245, -0.243, 0.0],
                size,
                base.with(|p| {
                    for (h, k) in p.hands.iter_mut().zip([1.0, -1.0]) {
                        *h = Hand {
                            at: v(0.42 * k, 1.08, 0.36),
                            palm: v(-0.4 * k, -0.8, 0.0),
                            fingers: v(0.2 * k, 0.0, 1.0),
                            elbow: v(-OUT.x * k, OUT.y, 0.0),
                            ..*h
                        };
                    }
                }),
            ),
        ),
        (1.28, pats(0.30)),
        (1.44, pats(-0.02)),
        (1.62, pats(0.28)),
        (1.78, pats(-0.02)),
        (2.05, pats(0.0)),
        (2.40, thumb(0.4)),
        (2.55, thumb(1.0)),
        (2.72, thumb(0.6)),
        (2.90, thumb(1.0)),
        (4.20, thumb(0.9)),
        (4.70, pats(0.0)),
    ];
    play(&keys, t)
}

/// The hand that takes the cap by its peak.
fn peak() -> Hand {
    Hand {
        at: v(-0.07, 1.73, 0.30),
        chin: 1.0,
        by: v(-0.07, 0.21, 0.205),
        palm: v(0.25, -0.35, -0.9),
        fingers: v(0.55, 0.75, -0.15),
        curl: 0.5,
        elbow: v(-0.5, 0.2, 0.0),
        ..default()
    }
}

/// A record: the cap comes off and goes round in the air, then he holds it to his chest. True while it is in his hand.
pub fn cap_off(t: f32) -> (Pose, bool) {
    const OFF: f32 = 0.55;
    let base = stand().with(|p| {
        p.look = v(-0.05, 0.05, 1.0);
        p.face = face(&[(LAUGH, 1.0), (JAW, 0.5), (BROWS, 0.6)]);
        p.hands[0] = Hand { at: v(0.42, 1.98, 0.10), palm: v(-1.0, 0.0, 0.0), fingers: v(0.2, 1.0, 0.0), curl: 1.4, ..default() };
        p.hands[1].at.x = -0.34;
    });
    let takes = base.with(|p| p.hands[1] = peak());
    let round = |t: f32| {
        let (s, c) = (t * 9.0).sin_cos();
        base.with(|p| {
            p.root.y = 0.05 * (t * 9.0).sin().max(0.0);
            p.hands[1] = Hand {
                at: v(-0.36 + 0.12 * c, 1.98 + 0.05 * s, 0.14),
                palm: v(0.3, 0.2, 0.9),
                fingers: v(-0.15 + 0.35 * c, 1.0, 0.0),
                curl: 0.7,
                ..default()
            };
            p.chest = v(4.0 * c, -4.0, 2.0 * s);
        })
    };
    // Moved, a little.
    let heart = stand().with(|p| {
        p.look = v(0.05, 0.0, 1.0);
        p.chest.y = 7.0;
        p.face = face(&[(SMILE, 1.0), (BROWS, 0.5)]);
        p.hands[0].at.x = 0.34;
        p.hands[1] = Hand {
            at: v(-0.20, 1.18, 0.29),
            palm: v(0.9, -0.25, -0.35),
            fingers: v(0.15, -0.55, 0.75),
            curl: 0.5,
            elbow: v(-0.5, 0.0, 0.0),
            ..default()
        };
    });
    let k = smooth((t - 1.1) / 0.2) * (1.0 - smooth((t - 3.0) / 0.3));
    let keys = [
        (0.0, base),
        (OFF - 0.25, base.with(|p| p.hands[1] = Hand { at: v(-0.36, 1.52, 0.42), chin: 0.0, ..peak() })),
        (OFF - 0.08, takes),
        (OFF + 0.05, takes),
        (0.80, takes.with(|p| p.hands[1] = Hand { at: v(-0.16, 1.92, 0.34), chin: 0.0, ..peak() })),
        (1.10, round(1.10)),
        (3.2, round(3.2)),
        (
            3.52,
            heart.with(|p| {
                p.hands[0] = Hand { at: v(0.52, 1.30, 0.26), palm: v(-0.5, -0.8, 0.0), fingers: v(0.3, 0.0, 0.95), ..default() };
                p.hands[1] = Hand { at: v(-0.40, 1.42, 0.36), ..p.hands[1] };
            }),
        ),
        (3.9, heart),
    ];
    (play(&keys, t).mix(&round(t), k), t >= OFF)
}

/// A strong wind wants his cap, and he does not let it go.
pub fn holds_cap(p: &mut Pose, s: usize, t: f32) {
    let k = if s == 0 { 1.0 } else { -1.0 };
    let gust = 0.5 + 0.5 * (t * 2.3).sin() * (t * 0.9).cos();
    p.hands[s] = Hand {
        chin: 1.0,
        by: v(0.05 * k, 0.315, 0.0),
        palm: v(-0.25 * k, -1.0, 0.0),
        fingers: v(-0.85 * k, 0.15, 0.5),
        curl: 0.15,
        elbow: v(0.6 * k, 0.3, 0.2),
        ..default()
    };
    p.chest.y += 4.0 * gust;
    p.tilt += 3.0 * gust * k;
}

/// All that a caddie does, frame by frame, with every golfer he meets.
#[cfg(test)]
pub(super) fn scripts(pal: &Skeleton, cap: bool) -> Vec<super::drill::Script> {
    use super::drill::{DT, dressed, raw};
    let frames = |long: f32| (0..(long / DT) as usize).map(|i| i as f32 * DT);
    let mut all = vec![
        frames(5.0).map(|t| ("praise", t, praise(t, true, pal.size), 22.0)).collect(),
        frames(if cap { 6.0 } else { 0.0 }).map(|t| ("cap off", t, cap_off(t).0, 22.0)).collect(),
    ];
    static ALL: std::sync::LazyLock<Vec<(super::SwingStyle, Skeleton)>> = std::sync::LazyLock::new(|| {
        let dress = |g: &fairwhirl_content::golfers::Golfer| Some((g.style, dressed(&raw(g.worn(0))?)?));
        fairwhirl_content::golfers::golfers().iter().filter_map(dress).collect()
    });
    for (style, skel) in ALL.iter() {
        let from = feel(*style, crate::play::Feeling::Thrilled, 3.2, 0).with(|p| p.root_yaw += CAMERA);
        let [to, front] = ways();
        for (how, name) in [(Meet::Five, "meets five"), (Meet::Bump, "meets fists")] {
            if Meet::of(how as u32, pal.size) != how {
                continue;
            }
            let hands = hands(how, *style, skel, &from);
            let pair = |t: f32| Pair { how, t, at: from.root.with_y(0.0) * skel.size, to, front, hands };
            let (at, way) = pair(MEETS).place(pal.size);
            let own = Quat::from_rotation_y(-way.x.atan2(way.z)) * (hands - at) / pal.size;
            let aim = pair(MEETS).aim(own, pal);
            all.push(frames(LONG).map(|t| (name, t, pair(t).caddie(aim, pal.size), 34.0)).collect());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            drill::{DT, dressed, everybody, missing, raw, stances, step},
            joints,
        },
        *,
    };
    use fairwhirl_content::golfers::golfers;

    /// Two hands touch, for every golfer with every caddie, right- and left-handed, and nobody's arm is in the other one.
    #[test]
    fn hands_meet() {
        let mut caddies: Vec<String> = golfers().into_iter().map(|g| g.caddie).collect();
        caddies.sort();
        caddies.dedup();
        let caddies: Vec<_> = caddies
            .iter()
            .filter_map(|c| {
                let raw = raw(c);
                if raw.is_none() {
                    missing(c);
                }
                Some((c, dressed(raw.as_ref()?)?, raw?))
            })
            .collect();
        everybody(|g, name, skel| {
            let (st, own) = (stances(g, skel)[0], raw(name).expect("a model"));
            for ((c, pal, theirs), how, left) in caddies.iter().flat_map(|c| {
                let ways = [0, 1].map(|n| Meet::of(n, c.1.size));
                ways.into_iter().flat_map(move |m| [(c, m, false), (c, m, true)])
            }) {
                let from = feel(g.style, crate::play::Feeling::Thrilled, 3.2, 0).with(|p| p.root_yaw += CAMERA);
                let mirror = |p: Pose| if left { p.mirror() } else { p };
                let x = |p: Vec3| if left { p * Vec3::new(-1.0, 1.0, 1.0) } else { p };
                let (mut now, mut other) = (Some(mirror(from)), None::<Pose>);
                let [to, front] = ways().map(x);
                let hands = x(hands(how, g.style, skel, &from));
                let mut aim = None;
                let (mut near, mut deep) = (f32::MAX, 0.0f32);
                for i in 0..(LONG / DT) as usize {
                    let t = i as f32 * DT;
                    let (want, rate) = how.golfer().at(g.style, t, &from);
                    let mut a = step(skel, &st, &mut now, &("meets", t, want, rate), DT, left);
                    let pair = Pair { how, t, at: x(from.root.with_y(0.0)) * skel.size, to, front, hands };
                    let (at, way) = pair.place(pal.size);
                    let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(way.x.atan2(way.z)));
                    let there = Pair { t: MEETS, ..pair }.place(pal.size);
                    let there =
                        Transform::from_translation(there.0).with_rotation(Quat::from_rotation_y(there.1.x.atan2(there.1.z)));
                    let own_hands = x(there.compute_affine().inverse().transform_point3(hands)) / pal.size;
                    let aim = *aim.get_or_insert_with(|| pair.aim(own_hands, pal));
                    let want = mirror(pair.caddie(aim, pal.size));
                    let pose = other.map_or(want, |o| o.follow(&want, 34.0, DT));
                    let mut b = pal.solve(&pose, [0.0; 2], [Vec2::ZERO; 2]);
                    other = Some(pose);
                    let base = |p: &Pose, size: f32| {
                        Transform::from_translation(p.root * size).with_rotation(Quat::from_rotation_y(p.root_yaw.to_radians()))
                    };
                    let one = base(&now.expect("a pose"), skel.size).compute_affine();
                    let two = place.compute_affine() * base(&pose, pal.size).compute_affine();
                    let side = usize::from(!left);
                    let touch = |s: &Solved, k: &Skeleton| touch(how, k, s, side);
                    let gap = one.transform_point3(touch(&a, skel)).distance(two.transform_point3(touch(&b, pal)));
                    if (MEETS..MEETS + STAYS).contains(&t) {
                        near = near.min(gap);
                    }
                    let (a, b) = (joints::solved(&own, skel, &mut a), joints::solved(theirs, pal, &mut b));
                    let bone = |r: &joints::Raw, n: &str| r.bones.iter().position(|b| b.0 == n).expect("a bone");
                    let line = |r: &joints::Raw, all: &[bevy::math::Affine3A], w: bevy::math::Affine3A, n: [&str; 2]| {
                        n.map(|n| w.transform_point3(all[bone(r, n)].translation.into()))
                    };
                    let hand = ["hand_l", "hand_r"][side];
                    let elbow = ["lowerarm_l", "lowerarm_r"][side];
                    // The trunk of each against the hand and elbow of the other.
                    for (arm, trunk) in [
                        (line(&own, &a, one, [elbow, hand]), line(theirs, &b, two, ["pelvis", "head"])),
                        (line(theirs, &b, two, [elbow, hand]), line(&own, &a, one, ["pelvis", "head"])),
                    ] {
                        for p in arm {
                            let k =
                                ((p - trunk[0]).dot(trunk[1] - trunk[0]) / trunk[0].distance_squared(trunk[1])).clamp(0.0, 1.0);
                            deep = deep.max(0.26 - p.distance(trunk[0].lerp(trunk[1], k)));
                        }
                    }
                }
                let who = format!("{name} and {c}, {how:?}, left {left}");
                assert!(near < 0.030, "{who}: the hands are {:.0} mm apart", near * 1000.0);
                assert!(deep <= 0.0, "{who}: a hand is {:.0} mm too near to the other's body", deep * 1000.0);
            }
        });
    }
}
