// SPDX-License-Identifier: Apache-2.0
//! Drawing with shapes, and the mark of the game. `cargo xtask package android` uses this file, too.

use glam::{Quat, Vec2, Vec3};

/// sRGB colour with alpha, 0 to 1.
pub type Ink = [f32; 4];

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Straight alpha.
    px: Vec<Ink>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h] }
    }
    /// Fills where `d` is below zero. Points run from -1 to 1 over the shorter side.
    pub fn fill(&mut self, d: impl Fn(Vec2) -> f32, ink: impl Fn(Vec2) -> Ink) {
        let half = self.w.min(self.h) as f32 * 0.5;
        for y in 0..self.h {
            for x in 0..self.w {
                let p = Vec2::new(x as f32 + 0.5 - self.w as f32 * 0.5, y as f32 + 0.5 - self.h as f32 * 0.5) / half;
                let cover = (0.5 - d(p) * half).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let mut c = ink(p);
                    c[3] *= cover;
                    self.over(x, y, c);
                }
            }
        }
    }
    pub fn over(&mut self, x: usize, y: usize, c: Ink) {
        let b = &mut self.px[y * self.w + x];
        let a = c[3] + b[3] * (1.0 - c[3]);
        if a > 1e-5 {
            for i in 0..3 {
                b[i] = (c[i] * c[3] + b[i] * b[3] * (1.0 - c[3])) / a;
            }
        }
        b[3] = a;
    }
    /// Straight RGBA, 8 bits a channel.
    pub fn bytes(&self) -> Vec<u8> {
        self.px.iter().flat_map(|c| c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect()
    }
}

pub fn hex(v: u32) -> Ink {
    let c = |s: u32| ((v >> s) & 255) as f32 / 255.0;
    [c(16), c(8), c(0), 1.0]
}
pub fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

pub fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
pub fn disc(p: Vec2, at: Vec2, r: f32) -> f32 {
    p.distance(at) - r
}

/// The mark of the game: a dimpled ball that spins.
pub fn emblem(px: usize) -> Canvas {
    let mut c = Canvas::new(px, px);
    whirl(&mut c);
    c
}

fn whirl(c: &mut Canvas) {
    let (navy, coral, sun, teal) = (hex(0x0E1B33), hex(0xFF5A4E), hex(0xFFC531), hex(0x12B5A6));
    for (k, ink) in [(0.0f32, coral), (2.094, sun), (4.189, teal)] {
        // A blade that gets thinner as it curls away.
        c.fill(
            |p| {
                let q = Vec2::from_angle(-k).rotate(p);
                let r = q.length();
                let a = (q.x.atan2(-q.y) - (r - 0.5) * 1.1).rem_euclid(std::f32::consts::TAU);
                let t = (a / 2.0).clamp(0.0, 1.0);
                let mid = 0.60 + 0.30 * t;
                let w = 0.20 * (1.0 - t).max(0.0).powf(0.8) + 0.004;
                if a > 2.0 { 0.3 } else { ((r - mid).abs() - w) * 0.8 }
            },
            |_| ink,
        );
    }
    c.fill(|p| disc(p, Vec2::ZERO, 0.56), |_| navy);
    c.fill(
        |p| disc(p, Vec2::ZERO, 0.50),
        |p| {
            let light = (1.0 - p.distance(v(-0.18, -0.20)) * 0.42).clamp(0.0, 1.0);
            blend(hex(0xB9C6DA), hex(0xFFFFFF), light)
        },
    );
    // Dimples on a sphere, in rows.
    c.fill(
        |p| {
            let z = (0.25 - p.length_squared()).max(0.0).sqrt() * 2.0;
            let q = Vec3::new(p.x * 2.0, p.y * 2.0, z);
            let q = Quat::from_rotation_z(0.5) * Quat::from_rotation_x(0.45) * q;
            let mut d = 9.0f32;
            for row in -3i32..=3 {
                let lat = row as f32 * 0.42;
                let n = (15.0 * lat.cos()).max(1.0) as i32;
                for k in 0..n {
                    let lon = (k as f32 + 0.5 * (row & 1) as f32) / n as f32 * std::f32::consts::TAU;
                    let s = Vec3::new(lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos());
                    d = d.min(q.distance(s) - 0.115);
                }
            }
            (d * 0.5).max(disc(p, Vec2::ZERO, 0.47))
        },
        |_| [0.45, 0.54, 0.68, 0.38],
    );
}
