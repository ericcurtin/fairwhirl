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
    /// Size of the club.
    pub fit: f32,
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

impl Hold {
    pub fn mix(&self, o: &Hold, t: f32) -> Hold {
        let mut h = *self;
        h.down += (o.down - h.down) * t;
        h.wrist = h.wrist.lerp(o.wrist, t);
        h.turn = h.turn.slerp(o.turn, t);
        for i in 0..5 {
            for j in 0..3 {
                h.fingers[i][j] = h.fingers[i][j].slerp(o.fingers[i][j], t);
            }
            for j in 0..4 {
                h.joints[i][j] = h.joints[i][j].lerp(o.joints[i][j], t);
            }
        }
        h
    }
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
    /// Where the knuckle and the tip of the thumb lie, degrees from the top
    /// towards the target, and how far the thumb is stretched.
    thumb: (f32, f32, f32),
    /// Air between the first two fingers, a share of the hand.
    trigger: f32,
}

/// Flesh of the parts of thumb and fingers, shares of the hand: half its
/// thickness, and how far its middle is from the bone, which runs along the back.
const FLESH: [[(f32, f32); 3]; 5] = [
    [(0.105, 0.030), (0.088, 0.030), (0.068, 0.054)],
    [(0.093, 0.064), (0.087, 0.056), (0.074, 0.032)],
    [(0.096, 0.069), (0.082, 0.050), (0.065, 0.022)],
    [(0.093, 0.067), (0.080, 0.050), (0.062, 0.021)],
    [(0.076, 0.045), (0.062, 0.029), (0.052, 0.018)],
];
/// Palm to bone.
const PALM: f32 = 0.195;
/// How close neighbours press together.
const SNUG: f32 = 0.93;

/// Radius of a grip or a shaft of full size, `d` metres from its end.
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

/// A part of a finger: a line with a thickness.
pub type Line = (Vec3, Vec3, f32);

/// Air between two parts.
pub fn gap(a: Line, b: Line) -> f32 {
    between((a.0, a.1), (b.0, b.1)) - a.2 - b.2
}

impl Shape {
    fn radius(&self, d: f32) -> f32 {
        radius(d / self.fit) * self.fit
    }

    /// Air between a part of a finger and the grip.
    #[allow(dead_code)]
    pub fn air(&self, part: Line) -> f32 {
        self.air_over(part, 0.0)
    }

    /// The same for a grip that is `more` thicker all round.
    fn air_over(&self, (a, b, thick): Line, more: f32) -> f32 {
        (0..=6)
            .map(|i| {
                let p = a.lerp(b, i as f32 / 6.0);
                p.xz().length() - self.radius(-p.y) - more - thick
            })
            .fold(f32::MAX, f32::min)
    }

    /// The side of a part that touches, at rest.
    fn pad(&self, finger: usize, part: usize) -> Vec3 {
        let way = self.joints[finger][part + 1] - self.joints[finger][part];
        // The thumb looks at the fingers.
        if finger == 0 { -self.axes[1] } else { self.axes[2] }.reject_from(way).normalize_or(self.axes[2])
    }

    /// The flesh of a part whose bone starts at `from` and is turned by `q` from rest.
    pub fn line(&self, finger: usize, part: usize, from: Vec3, q: Quat) -> Line {
        let (thick, off) = FLESH[finger][part];
        let a = from + q * self.pad(finger, part) * off * self.long;
        (a, a + q * (self.joints[finger][part + 1] - self.joints[finger][part]), thick * self.long)
    }

    pub fn parts(&self, h: &Hold, fingers: &[usize]) -> Vec<Line> {
        fingers.iter().flat_map(|i| (0..3).map(|j| self.line(*i, j, h.joints[*i][j], h.fingers[*i][j]))).collect()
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
        let high = self.radius(lie.down) + PALM * self.long;
        let wrist = down * lie.down - f * lie.along * self.long - palm * high;

        let mut hold = Hold { down: lie.down, wrist, turn, fingers: [[turn; 3]; 5], joints: [[wrist; 4]; 5] };
        // Fingers run a little down the grip, side by side. The middle one leads.
        let skew = (lie.slant * SKEW).to_radians();
        let mut rows = [[0.0; 3]; 5];
        for i in [2, 1, 3, 4] {
            let rest = &self.joints[i];
            let mut p = wrist + turn * rest[0];
            let mut bend = -0.30f32;
            hold.joints[i][0] = p;
            for j in 0..3 {
                let part = rest[j + 1] - rest[j];
                let long = part.length();
                let over = if i == 4 { over } else { 0.0 };
                let mut lean = skew * [1.0, 0.6, 0.2][j];
                // It leans towards its neighbour.
                if i != 2 {
                    let (next, way) = if i == 1 { (2, 1.0) } else { (i - 1, -1.0) };
                    let part = (j + 1).min(2);
                    let wide = (FLESH[i][part].0 + FLESH[next][part].0) * SNUG;
                    let room = if i == 1 { lie.trigger } else { 0.0 };
                    let want = rows[next][j] + way * (wide + room) * self.long / skew.cos();
                    lean = ((want + p.y) / long).clamp(-0.62, 0.62).asin();
                }
                let rest_way = part.normalize();
                let rest_hinge = rest_way.cross(n0).normalize();
                let back = Mat3::from_cols(rest_way, rest_hinge, rest_way.cross(rest_hinge)).transpose();
                let pose = |b: f32| {
                    let to = (e * b.cos() + palm * b.sin()) * lean.cos() + down * lean.sin();
                    let hinge = to.cross(palm * b.cos() - e * b.sin()).normalize();
                    Quat::from_mat3(&(Mat3::from_cols(to, hinge, to.cross(hinge)) * back)).normalize()
                };
                let free = |b: f32| {
                    let (a, b, thick) = self.line(i, j, p, pose(b));
                    // The root of a finger that goes over another stays low.
                    let a = if j == 0 && over > 0.0 { a.lerp(b, 0.7) } else { a };
                    self.air_over((a, b, thick), over)
                };
                let most = bend + [1.75, 1.95, 1.30][j];
                let mut b = bend + if j == 0 { 0.0 } else { 0.06 };
                // It opens to get over what is in the way.
                while j == 0 && b > -1.1 && free(b) <= 0.0 {
                    b -= 0.03;
                }
                // A short hand on a thick grip opens further along too.
                while j > 0 && b > bend - 0.5 && free(b) < -0.003 {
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
                hold.fingers[i][j] = pose(lo);
                bend = lo;
                p += hold.fingers[i][j] * part;
                hold.joints[i][j + 1] = p;
                rows[i][j] = -p.y;
            }
        }

        // The thumb: its last part lies on the grip, the rest reaches there.
        let rest = &self.joints[0];
        let from = wrist + turn * rest[0];
        let long = [0, 1, 2].map(|j| rest[j].distance(rest[j + 1]));
        let pad = |j: usize| (FLESH[0][j].0 + FLESH[0][j].1) * self.long;
        let round = |deg: f32| {
            let (s, c) = deg.to_radians().sin_cos();
            top * c + face * s
        };
        let (a0, a1, stretch) = lie.thumb;
        let at = |d: f32| down * d + round(a0) * (self.radius(d) + pad(1));
        let reach = (long[0] + long[1]) * stretch;
        let mut d = -from.y;
        while d < 0.5 && at(d + 0.001).distance(from) < reach {
            d += 0.001;
        }
        let knuckle = at(d);
        // The tip goes round the grip as far as it is told to.
        let tip = |k: f32| down * k + round(a1) * (self.radius(k) + pad(2));
        let mut k = d;
        while k < d + long[2] && tip(k).distance(knuckle) < long[2] {
            k += 0.0005;
        }
        let end = knuckle + (tip(k) - knuckle).normalize_or(down) * long[2];
        self.lay_thumb(&mut hold, knuckle, end, round(a0), top);
        hold
    }

    /// Bends the thumb so that its last part runs from `knuckle` to `end`, bulging to `out`, the pad towards the grip.
    fn lay_thumb(&self, hold: &mut Hold, knuckle: Vec3, end: Vec3, out: Vec3, top: Vec3) {
        let (rest, turn, down) = (&self.joints[0], hold.turn, Vec3::NEG_Y);
        let from = hold.wrist + turn * rest[0];
        let long = [0, 1, 2].map(|j| rest[j].distance(rest[j + 1]));
        let line = knuckle - from;
        let c = line.length().min((long[0] + long[1]) * 0.998);
        let cos = ((long[0] * long[0] + c * c - long[1] * long[1]) / (2.0 * long[0] * c)).clamp(-1.0, 1.0);
        let dir = line.normalize_or(down);
        let pole = out.reject_from(dir).normalize_or(top);
        let mid = from + dir * long[0] * cos + pole * long[0] * (1.0 - cos * cos).sqrt();
        let points = [from, mid, knuckle, end];
        let mut q = turn;
        for j in 0..3 {
            let part = (rest[j + 1] - rest[j]).normalize();
            let aim = (points[j + 1] - points[j]).normalize_or(down);
            q = Quat::from_rotation_arc(q * part, aim) * q;
            // It rolls until its pad looks at the grip.
            let middle = points[j].lerp(points[j + 1], 0.5);
            let inward = -(middle.with_y(0.0)).reject_from(aim).normalize_or(-top);
            let now = q * self.pad(0, j);
            let roll = now.cross(inward).dot(aim).atan2(now.dot(inward));
            q = Quat::from_axis_angle(aim, roll * [0.35, 0.8, 1.0][j]) * q;
            hold.fingers[0][j] = q;
        }
        hold.joints[0] = points;
    }

    /// The lead hand alone. `apart` turns it round to the target side, 0 to 1,
    /// as a hand holds the end of a hockey stick.
    pub fn lead(&self, side: f32, top: Vec3, kind: Kind, apart: f32) -> Hold {
        // A finger's breadth of club shows above the hand.
        let down = 0.010 + if matches!(kind, Kind::Putt) { 0.70 } else { 0.47 } * self.long;
        let lie = match kind {
            Kind::Swing => Lie { down, over: 14.0, slant: 57.0, along: 1.05, thumb: (-20.0, -14.0, 0.95), trigger: 0.0 },
            Kind::Putt => Lie { down, over: 10.0, slant: 68.0, along: 1.13, thumb: (-8.0, 0.0, 0.95), trigger: 0.0 },
        };
        let to = Lie { down: down + 0.004, over: -36.0, slant: 66.0, along: 1.10, thumb: (38.0, 44.0, 0.92), ..lie };
        let mix = |a: f32, b: f32| a + (b - a) * apart;
        let thumb = (mix(lie.thumb.0, to.thumb.0), mix(lie.thumb.1, to.thumb.1), mix(lie.thumb.2, to.thumb.2));
        self.close(
            side,
            true,
            top,
            Lie {
                over: mix(lie.over, to.over),
                down: mix(lie.down, to.down),
                slant: mix(lie.slant, to.slant),
                along: mix(lie.along, to.along),
                thumb,
                ..lie
            },
            0.0,
        )
    }

    /// The trail hand below the lead hand, moved up until they touch.
    pub fn trail(&self, side: f32, top: Vec3, kind: Kind, above: (&Shape, &Hold)) -> Hold {
        let lie = |down: f32| match kind {
            Kind::Swing => Lie { down, over: 8.0, slant: 58.0, along: 1.02, thumb: (12.0, 58.0, 0.95), trigger: 0.030 },
            Kind::Putt => Lie { down, over: 6.0, slant: 74.0, along: 1.00, thumb: (6.0, 12.0, 0.92), trigger: 0.015 },
        };
        let lead = above.0.parts(above.1, &[1]);
        let free = |down: f32| {
            let h = self.close(side, false, top, lie(down), 0.0);
            self.parts(&h, &[3]).iter().flat_map(|a| lead.iter().map(|b| gap(*a, *b))).fold(f32::MAX, f32::min)
        };
        let (mut lo, mut hi) = (0.080, 0.200);
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if free(mid) > 0.0 { hi = mid } else { lo = mid }
        }
        // The little finger rests between the first two fingers of the lead hand.
        self.close(side, false, top, lie((lo + hi) * 0.5), above.0.long * FLESH[1][1].0 * 1.7)
    }

    /// The trail hand by itself, `down` metres from the end.
    pub fn split(&self, side: f32, top: Vec3, down: f32) -> Hold {
        let lie = Lie { down, over: 24.0, slant: 52.0, along: 1.02, thumb: (20.0, 50.0, 0.90), trigger: 0.0 };
        self.close(side, false, top, lie, 0.0)
    }

    /// An empty fist: closed on next to nothing, the thumb across the first two fingers.
    pub fn fist(&self, side: f32, top: Vec3) -> Hold {
        let lie = Lie { down: 0.30, over: 24.0, slant: 6.0, along: 0.80, thumb: (20.0, 70.0, 0.90), trigger: 0.0 };
        let mut hold = Shape { fit: self.fit * 0.2, ..*self }.close(side, false, top, lie, 0.0);
        let over = |finger: usize, part: usize, h: &Hold| {
            let middle = h.joints[finger][1].lerp(h.joints[finger][2], 0.5);
            let back = FLESH[finger][1].0 - FLESH[finger][1].1;
            let out = middle.with_y(0.0).normalize_or(top);
            (middle + out * (back + FLESH[0][part].0 + FLESH[0][part].1) * self.long, out)
        };
        let ((knuckle, out), (tip, _)) = (over(1, 1, &hold), over(2, 2, &hold));
        self.lay_thumb(&mut hold, knuckle, tip, out, top);
        hold
    }

    /// A fist round a pole, straight across the palm.
    pub fn pole(&self, side: f32, top: Vec3, down: f32) -> Hold {
        let lie = Lie { down, over: 24.0, slant: 6.0, along: 0.96, thumb: (20.0, 70.0, 0.90), trigger: 0.0 };
        self.close(side, false, top, lie, 0.0)
    }
}

/// Share of the slant of the hand that its fingers keep.
const SKEW: f32 = 0.35;
