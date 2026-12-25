// SPDX-License-Identifier: Apache-2.0
//! Small geometry and noise helpers for building land.

use alloc::vec::Vec;
use glam::DVec2;

pub fn smooth(lo: f64, hi: f64, v: f64) -> f64 {
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sq(v: f64) -> f64 {
    v * v
}

pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Smooth minimum: like `min`, rounded over about `k`.
pub fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    mix(b, a, h) - k * h * (1.0 - h)
}

fn hash(x: i64, y: i64, seed: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed;
    h = (h ^ (h >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 32)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Gradient noise, about -1 to 1.
pub fn noise(p: DVec2, seed: u64) -> f64 {
    let c = p.floor();
    let f = p - c;
    let (cx, cy) = (c.x as i64, c.y as i64);
    let corner = |ox: i64, oy: i64| {
        let a = hash(cx + ox, cy + oy, seed) * core::f64::consts::TAU;
        libm::cos(a) * (f.x - ox as f64) + libm::sin(a) * (f.y - oy as f64)
    };
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(f.x), fade(f.y));
    mix(mix(corner(0, 0), corner(1, 0), u), mix(corner(0, 1), corner(1, 1), u), v) * 1.5
}

pub fn fbm(p: DVec2, octaves: u32, seed: u64) -> f64 {
    let (mut sum, mut amp, mut q) = (0.0, 0.5, p);
    for i in 0..octaves {
        sum += noise(q, seed.wrapping_add(i as u64 * 101)) * amp;
        q = q * 2.03 + DVec2::splat(17.3);
        amp *= 0.5;
    }
    sum
}

/// Rounds the corners of a closed outline.
pub fn chaikin(points: &[DVec2], rounds: u32) -> Vec<DVec2> {
    let mut p = points.to_vec();
    for _ in 0..rounds {
        let n = p.len();
        p = (0..n).flat_map(|i| [p[i].lerp(p[(i + 1) % n], 0.25), p[i].lerp(p[(i + 1) % n], 0.75)]).collect();
    }
    p
}

/// Distance to a closed outline, negative inside.
pub fn outline(poly: &[DVec2], p: DVec2) -> f64 {
    let (mut best, mut inside) = (f64::MAX, false);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ab, ap) = (b - a, p - a);
        let t = (ap.dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        best = best.min((ap - ab * t).length_squared());
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * ab.x {
            inside = !inside;
        }
    }
    libm::sqrt(best) * if inside { -1.0 } else { 1.0 }
}

/// An open smooth line with a value carried along it.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub points: Vec<DVec2>,
    pub values: Vec<f64>,
    /// Distance from the start to each point.
    pub along: Vec<f64>,
}

/// Where a point falls on a line.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub distance: f64,
    /// Offset to the right of the direction of travel.
    pub side: f64,
    pub along: f64,
    pub value: f64,
}

impl Line {
    /// Catmull-Rom through the points, sampled every few metres.
    pub fn new(knots: &[(DVec2, f64)]) -> Self {
        let mut l = Line::default();
        let n = knots.len();
        for i in 0..n.saturating_sub(1) {
            let k = |j: isize| knots[(i as isize + j).clamp(0, n as isize - 1) as usize];
            let (p0, p1, p2, p3) = (k(-1).0, k(0).0, k(1).0, k(2).0);
            let steps = libm::ceil(p1.distance(p2) / 6.0).max(1.0) as usize;
            for s in 0..steps {
                let t = s as f64 / steps as f64;
                let q = (p1 * 2.0
                    + (p2 - p0) * t
                    + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t * t
                    + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t * t * t)
                    * 0.5;
                l.push(q, mix(k(0).1, k(1).1, smooth(0.0, 1.0, t)));
            }
        }
        if let Some(e) = knots.last() {
            l.push(e.0, e.1);
        }
        l
    }
    fn push(&mut self, p: DVec2, v: f64) {
        let along = self.points.last().map_or(0.0, |q| self.along.last().unwrap_or(&0.0) + q.distance(p));
        self.points.push(p);
        self.values.push(v);
        self.along.push(along);
    }
    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }
    pub fn near(&self, p: DVec2) -> Near {
        let mut best = Near { distance: f64::MAX, side: 0.0, along: 0.0, value: 0.0 };
        for i in 0..self.points.len().saturating_sub(1) {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let off = p - (a + ab * t);
            let d = off.length();
            if d < best.distance {
                best = Near {
                    distance: d,
                    // World z grows towards the player, so right is this sign.
                    // Past the ends it goes straight on.
                    side: ab.normalize_or_zero().perp_dot(p - a),
                    along: mix(self.along[i], self.along[i + 1], t),
                    value: mix(self.values[i], self.values[i + 1], t),
                };
            }
        }
        best
    }
    pub fn at(&self, along: f64) -> DVec2 {
        let i = self.along.partition_point(|a| *a <= along).clamp(1, self.points.len() - 1);
        let (a, b) = (self.along[i - 1], self.along[i]);
        self.points[i - 1].lerp(self.points[i], ((along - a) / (b - a).max(1e-9)).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_signs_and_line_sides() {
        let sq = [DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0), DVec2::new(10.0, 10.0), DVec2::new(0.0, 10.0)];
        assert!((outline(&sq, DVec2::new(5.0, 5.0)) + 5.0).abs() < 1e-9);
        assert!((outline(&sq, DVec2::new(13.0, 5.0)) - 3.0).abs() < 1e-9);
        let l = Line::new(&[(DVec2::ZERO, 1.0), (DVec2::new(0.0, -100.0), 3.0)]);
        let n = l.near(DVec2::new(4.0, -50.0));
        assert!(n.side > 3.9 && (n.along - 50.0).abs() < 0.1 && (n.value - 2.0).abs() < 0.1);
        assert!((l.at(25.0).y + 25.0).abs() < 1e-6);
        assert!((l.near(DVec2::new(4.0, 30.0)).side - 4.0).abs() < 1e-6);
    }

    #[test]
    fn noise_is_bounded_and_repeatable() {
        for i in 0..2000 {
            let p = DVec2::new(i as f64 * 0.37 - 300.0, i as f64 * -0.21);
            let n = noise(p, 3);
            assert!(n.abs() < 1.3 && n == noise(p, 3));
        }
    }
}
