// SPDX-License-Identifier: Apache-2.0
//! Hands closed round a club. Everything here is in the frame of the club: the
//! end of the grip at the origin, the shaft down -Y, the face towards +X.

use bevy::prelude::*;

/// Which way the hands take the club.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The little finger of the trail hand lies over the lead hand.
    Swing,
    /// Both thumbs down the front.
    Putt,
}

/// One hand at rest, from the wrist, in the space of the model.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Along the fingers, across to the thumb, out of the palm.
    pub axes: [Vec3; 3],
    /// Wrist to the middle knuckle.
    pub long: f32,
    /// Thumb, index, middle, ring, little finger: three joints and the tip.
    pub joints: [[Vec3; 4]; 5],
}

/// A hand on the club: where the wrist is and how each bone turns from rest.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// Middle of the hand, metres from the end of the grip.
    pub down: f32,
    pub wrist: Vec3,
    pub turn: Quat,
    pub fingers: [[Quat; 3]; 5],
    pub joints: [[Vec3; 4]; 5],
}

/// How a palm lies on the grip.
#[derive(Clone, Copy)]
struct Lie {
    /// Middle of the hand, metres from the end of the grip.
    down: f32,
    /// Where on the round grip the palm lies: degrees from the side of the
    /// hand, positive over the top.
    over: f32,
    /// Slant of the grip across the hand, degrees.
    slant: f32,
    /// Where the grip crosses the hand, shares of its length.
    along: f32,
    /// Where the thumb lies, degrees from the top towards the target.
    thumb: f32,
}

/// Half the thickness of the parts of a finger and of the palm, shares of the hand.
const THICK: [f32; 3] = [0.086, 0.078, 0.062];
const THUMB: [f32; 3] = [0.110, 0.100, 0.088];
const PALM: f32 = 0.118;

/// Radius of a grip or a shaft, `d` metres from its end.
pub fn radius(d: f32) -> f32 {
    const AT: [(f32, f32); 6] =
        [(0.0, 0.0128), (0.013, 0.0128), (0.05, 0.0122), (0.14, 0.0112), (0.266, 0.0098), (0.272, 0.0076)];
    let i = AT.partition_point(|a| a.0 <= d).clamp(1, AT.len() - 1);
    let (a, b) = (AT[i - 1], AT[i]);
    a.1 + (b.1 - a.1) * ((d - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Shortest way between two lines with ends.
pub fn between(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f32 {
    let (u, v, w) = (a.1 - a.0, b.1 - b.0, a.0 - b.0);
    let (uu, vv, uv) = (u.length_squared().max(1e-9), v.length_squared().max(1e-9), u.dot(v));
    let (uw, vw) = (u.dot(w), v.dot(w));
    let den = uu * vv - uv * uv;
    let s = if den > 1e-10 { ((uv * vw - vv * uw) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((uv * s + vw) / vv).clamp(0.0, 1.0);
    let s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    (a.0 + u * s).distance(b.0 + v * t)
}

/// Air between a part of a finger, `thick` to its skin, and the grip.
#[allow(dead_code)]
pub fn air(a: Vec3, b: Vec3, thick: f32) -> f32 {
    air_over(a, b, thick, 0.0)
}

/// The same for a grip that is `more` thicker all round.
fn air_over(a: Vec3, b: Vec3, thick: f32, more: f32) -> f32 {
    (0..=6)
        .map(|i| {
            let p = a.lerp(b, i as f32 / 6.0);
            p.xz().length() - radius(-p.y) - more - thick
        })
        .fold(f32::MAX, f32::min)
}

impl Shape {
    pub fn thick(&self, finger: usize, part: usize) -> f32 {
        let small = if finger == 4 { 0.84 } else { 1.0 };
        self.long * if finger == 0 { THUMB[part] } else { THICK[part] * small }
    }

    /// Closes the hand of side `side` (1 left, -1 right) on the grip. `top` is
    /// the side of the grip the thumbs lie on. The little finger goes over
    /// something `over` thick.
    fn close(&self, side: f32, lead: bool, top: Vec3, lie: Lie, over: f32) -> Hold {
        let [f0, a0, n0] = self.axes;
        let (down, face) = (Vec3::NEG_Y, Vec3::X);
        let (sin, cos) = lie.over.to_radians().sin_cos();
        let palm = -(face * if lead { cos } else { -cos } + top * sin);
        let e = down.cross(palm) * side;
        let (ss, sc) = lie.slant.to_radians().sin_cos();
        let (f, a) = (down * ss + e * sc, down * sc - e * ss);
        let turn = Quat::from_mat3(&(Mat3::from_cols(f, a, palm) * Mat3::from_cols(f0, a0, n0).transpose())).normalize();
        let high = radius(lie.down) + PALM * self.long;
        let wrist = down * lie.down - f * lie.along * self.long - palm * high;

        let mut hold = Hold { down: lie.down, wrist, turn, fingers: [[turn; 3]; 5], joints: [[wrist; 4]; 5] };
        for i in 1..5 {
            let rest = &self.joints[i];
            let mut p = wrist + turn * rest[0];
            // Side by side, more square to the shaft than the hand is.
            let own = (turn * (rest[1] - rest[0])).reject_from(palm).normalize();
            let way = own.lerp(e, 0.62).reject_from(palm).normalize();
            let hinge = way.cross(palm);
            let mut bend = -0.30f32;
            hold.joints[i][0] = p;
            for j in 0..3 {
                let part = rest[j + 1] - rest[j];
                let (long, thick) = (part.length(), self.thick(i, j));
                let dir = |b: f32| way * b.cos() + palm * b.sin();
                let over = if i == 4 { over } else { 0.0 };
                // The root of a finger that goes over another stays low.
                let root = if j == 0 && over > 0.0 { 0.7 } else { 0.0 };
                let free = |b: f32| air_over(p + dir(b) * long * root, p + dir(b) * long, thick, over);
                let most = bend + [1.75, 1.95, 1.30][j];
                let from = bend + if j == 0 { 0.0 } else { 0.06 };
                let mut b = from;
                // The first joint opens to get over what is in the way.
                while j == 0 && over > 0.0 && b > -1.1 && free(b) <= 0.0 {
                    b -= 0.03;
                }
                let from = b;
                while b < most && free(b) > 0.0 {
                    b += 0.03;
                }
                let (mut lo, mut hi) = ((b - 0.03).max(from), b);
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    if free(mid) > 0.0 { lo = mid } else { hi = mid }
                }
                bend = lo;
                let rest_way = part.normalize();
                let rest_hinge = rest_way.cross(n0).normalize();
                let to = dir(bend);
                hold.fingers[i][j] = Quat::from_mat3(
                    &(Mat3::from_cols(to, hinge, to.cross(hinge))
                        * Mat3::from_cols(rest_way, rest_hinge, rest_way.cross(rest_hinge)).transpose()),
                )
                .normalize();
                p += to * long;
                hold.joints[i][j + 1] = p;
            }
        }

        // The thumb: its last part lies along the grip, the rest reaches there.
        let rest = &self.joints[0];
        let (sin, cos) = lie.thumb.to_radians().sin_cos();
        let out = top * cos + face * sin;
        let from = wrist + turn * rest[0];
        let long = [0, 1, 2].map(|j| rest[j].distance(rest[j + 1]));
        let at = |d: f32| down * d + out * (radius(d) + self.thick(0, 2));
        let reach = (long[0] + long[1]) * 0.965;
        let mut d = -from.y;
        while d < 0.5 && at(d + 0.001).distance(from) < reach {
            d += 0.001;
        }
        let knuckle = at(d);
        let line = knuckle - from;
        let c = line.length().min((long[0] + long[1]) * 0.998);
        let cos = ((long[0] * long[0] + c * c - long[1] * long[1]) / (2.0 * long[0] * c)).clamp(-1.0, 1.0);
        let dir = line.normalize_or(down);
        let pole = out.reject_from(dir).normalize_or(top);
        let mid = from + dir * long[0] * cos + pole * long[0] * (1.0 - cos * cos).sqrt();
        let points = [from, mid, knuckle, at(d + long[2])];
        let mut q = turn;
        for j in 0..3 {
            let now = q * (rest[j + 1] - rest[j]).normalize();
            let aim = (points[j + 1] - points[j]).normalize_or(down);
            q = Quat::from_rotation_arc(now, aim) * q;
            hold.fingers[0][j] = q;
        }
        hold.joints[0] = points;
        hold
    }

    /// The lead hand alone.
    pub fn lead(&self, side: f32, top: Vec3, kind: Kind) -> Hold {
        let lie = match kind {
            Kind::Swing => Lie { down: 0.062, over: 24.0, slant: 36.0, along: 0.84, thumb: -20.0 },
            Kind::Putt => Lie { down: 0.062, over: 14.0, slant: 42.0, along: 0.80, thumb: -8.0 },
        };
        self.close(side, true, top, lie, 0.0)
    }

    fn parts(&self, h: &Hold, fingers: &[usize]) -> Vec<(Vec3, Vec3, f32)> {
        fingers.iter().flat_map(|i| (0..3).map(|j| (h.joints[*i][j], h.joints[*i][j + 1], self.thick(*i, j)))).collect()
    }

    /// The trail hand below the lead hand, moved up until they touch.
    pub fn trail(&self, side: f32, top: Vec3, kind: Kind, above: (&Shape, &Hold)) -> Hold {
        let lie = |down: f32| match kind {
            Kind::Swing => Lie { down, over: 14.0, slant: 40.0, along: 0.90, thumb: 24.0 },
            Kind::Putt => Lie { down, over: 10.0, slant: 48.0, along: 0.88, thumb: 8.0 },
        };
        let lead = above.0.parts(above.1, &[1]);
        let gap = |down: f32| {
            let h = self.close(side, false, top, lie(down), 0.0);
            self.parts(&h, &[3])
                .iter()
                .flat_map(|a| lead.iter().map(move |b| between((a.0, a.1), (b.0, b.1)) - a.2 - b.2))
                .fold(f32::MAX, f32::min)
        };
        let (mut lo, mut hi) = (0.090, 0.200);
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if gap(mid) > 0.0 { hi = mid } else { lo = mid }
        }
        let down = (lo + hi) * 0.5;
        // The little finger rests between the first two fingers of the lead hand.
        self.close(side, false, top, lie(down), above.0.thick(1, 1) * 2.0)
    }

    /// The trail hand by itself, `down` metres from the end.
    pub fn split(&self, side: f32, top: Vec3, down: f32) -> Hold {
        self.close(side, false, top, Lie { down, over: -4.0, slant: 20.0, along: 0.94, thumb: 30.0 }, 0.0)
    }
}
