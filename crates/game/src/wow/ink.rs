// SPDX-License-Identifier: Apache-2.0
//! The cartoons of the special effects, drawn by the program itself: pigs, ducks, birds, stars and what stands behind
//! a comic word. Shapes laid over one another, each with a dark line around it.

use bevy::{
    asset::RenderAssetUsages,
    image::Image,
    math::{Rect, Vec2, vec2},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::{PI, TAU};

/// A cell of the sheet: left, top and side, in eighths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell(pub u8, pub u8, pub u8);

pub const PIG: Cell = Cell(0, 0, 2);
pub const WING: Cell = Cell(2, 0, 2);
pub const EAGLE: Cell = Cell(4, 0, 2);
pub const EAGLE_WING: Cell = Cell(6, 0, 2);
pub const ALBATROSS: Cell = Cell(0, 2, 2);
pub const ALBATROSS_WING: Cell = Cell(2, 2, 2);
pub const DUCK: Cell = Cell(4, 2, 2);
pub const SAUCER: Cell = Cell(6, 2, 2);
pub const MIRROR: Cell = Cell(0, 4, 2);
pub const BIRD: Cell = Cell(2, 4, 1);
pub const BIRD_WING: Cell = Cell(3, 4, 1);
pub const STAR: Cell = Cell(2, 5, 1);
pub const SPARK: Cell = Cell(3, 5, 1);
pub const CROWN: Cell = Cell(4, 4, 1);
pub const HEART: Cell = Cell(5, 4, 1);
pub const NOTE: Cell = Cell(4, 5, 1);
pub const FLAME: Cell = Cell(5, 5, 1);
pub const BALL: Cell = Cell(6, 4, 1);
pub const PUFF: Cell = Cell(6, 5, 1);
pub const DOT: Cell = Cell(0, 6, 1);
pub const PLAIN: Cell = Cell(2, 6, 1);

/// Pixels of one side of the sheet.
const SIDE: usize = 1024;
/// And of what stands behind a word.
const BURST: usize = 512;

impl Cell {
    /// Corners in the order of a strip: top left, top right, bottom left, bottom right.
    pub fn uv(self, mirrored: bool) -> [[f32; 2]; 4] {
        // A little inside, so that no neighbour shines in.
        let e = 1.5 / SIDE as f32;
        let (x, y, s) = (self.0 as f32 / 8.0, self.1 as f32 / 8.0, self.2 as f32 / 8.0);
        let (mut l, mut r) = (x + e, x + s - e);
        if mirrored {
            std::mem::swap(&mut l, &mut r);
        }
        [[l, y + e], [r, y + e], [l, y + s - e], [r, y + s - e]]
    }
    /// The middle of it, on all corners.
    pub fn middle(self) -> [[f32; 2]; 4] {
        let h = self.2 as f32 * 0.5;
        [[(self.0 as f32 + h) / 8.0, (self.1 as f32 + h) / 8.0]; 4]
    }
}

/// From -1 to 1, y upwards.
enum Form {
    Oval(Vec2, Vec2, f32),
    /// Two round ends of their own size, and what is between.
    Limb(Vec2, Vec2, f32, f32),
    /// Corners, and how round they are.
    Poly(Vec<Vec2>, f32),
}
use Form::*;

impl Form {
    /// How far outside of it `p` is. Negative inside.
    fn off(&self, p: Vec2) -> f32 {
        match self {
            Oval(at, r, turn) => {
                let q = Vec2::from_angle(-turn).rotate(p - *at);
                let k = (q / *r).length();
                // Near enough for the edge, and that is all one sees.
                if k < 1e-4 { -r.min_element() } else { k * (k - 1.0) / (q / (*r * *r)).length() }
            }
            Limb(a, b, ra, rb) => {
                let k = ((p - *a).dot(*b - *a) / (*b - *a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                p.distance(a.lerp(*b, k)) - (ra + (rb - ra) * k)
            }
            Poly(v, round) => {
                let (mut d, mut inside) = (f32::MAX, false);
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    let k = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                    d = d.min(p.distance(a.lerp(b, k)));
                    if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                        inside = !inside;
                    }
                }
                (if inside { -d } else { d }) - round
            }
        }
    }
}

struct Coat {
    form: Form,
    ink: [f32; 3],
    alpha: f32,
    /// The dark line around it.
    line: f32,
    /// Darker towards the bottom.
    shade: f32,
}

const DARK: [f32; 3] = [0.10, 0.07, 0.14];

fn coat(ink: u32, form: Form) -> Coat {
    let c = |s: u32| ((ink >> s) & 255) as f32 / 255.0;
    Coat { form, ink: [c(16), c(8), c(0)], alpha: 1.0, line: 0.045, shade: 0.0 }
}

impl Coat {
    fn bare(self) -> Self {
        Self { line: 0.0, ..self }
    }
    fn line(self, line: f32) -> Self {
        Self { line, ..self }
    }
    fn shade(self, shade: f32) -> Self {
        Self { shade, ..self }
    }
    fn thin(self, alpha: f32) -> Self {
        Self { alpha, line: 0.0, ..self }
    }
}

fn oval(x: f32, y: f32, a: f32, b: f32) -> Form {
    Oval(vec2(x, y), vec2(a, b), 0.0)
}
fn limb(a: (f32, f32), b: (f32, f32), ra: f32, rb: f32) -> Form {
    Limb(a.into(), b.into(), ra, rb)
}
fn poly(v: &[(f32, f32)], round: f32) -> Form {
    Poly(v.iter().map(|p| Vec2::from(*p)).collect(), round)
}
/// A star with so many points, the inner corners at `k`.
fn star(n: usize, r: f32, k: f32, turn: f32, round: f32) -> Form {
    let v = (0..n * 2).map(|i| Vec2::from_angle(turn + PI * i as f32 / n as f32) * if i % 2 == 0 { r } else { r * k });
    Poly(v.collect(), round)
}

fn pig() -> Vec<Coat> {
    let (pink, deep) = (0xFF9DB5, 0xF2708F);
    let mut v = vec![];
    // A curl for a tail.
    for i in 0..9 {
        let p = |i: f32| {
            let a = i * 0.85;
            (-0.74 - i * 0.022 + 0.085 * a.cos(), 0.16 + 0.085 * a.sin())
        };
        v.push(coat(deep, limb(p(i as f32), p(i as f32 + 1.0), 0.032, 0.032)).line(0.03));
    }
    for (x, k) in [(-0.42, deep), (0.16, deep), (-0.28, pink), (0.30, pink)] {
        v.push(coat(k, limb((x, -0.35), (x - 0.10, -0.68), 0.12, 0.09)));
        v.push(coat(0x6B3A4A, limb((x - 0.10, -0.70), (x - 0.11, -0.74), 0.085, 0.085)).line(0.03));
    }
    v.push(coat(pink, oval(-0.10, -0.06, 0.62, 0.44)).shade(0.22));
    v.push(coat(0xFFFFFF, Oval(vec2(-0.16, 0.20), vec2(0.34, 0.09), 0.08)).thin(0.35));
    v.push(coat(deep, poly(&[(0.28, 0.40), (0.22, 0.72), (0.48, 0.52)], 0.03)));
    v.push(coat(pink, oval(0.46, 0.20, 0.33, 0.31)).shade(0.12));
    v.push(coat(deep, poly(&[(0.50, 0.44), (0.58, 0.76), (0.72, 0.42)], 0.03)));
    v.push(coat(0xFF7F9C, oval(0.76, 0.10, 0.13, 0.145)));
    for y in [0.05, 0.155] {
        v.push(coat(0x7A2B42, oval(0.80, y, 0.028, 0.036)).bare());
    }
    // It knows how good it looks.
    v.push(coat(0x14131C, limb((0.24, 0.31), (0.70, 0.31), 0.022, 0.022)).bare());
    v.push(coat(0x14131C, poly(&[(0.33, 0.32), (0.50, 0.32), (0.47, 0.19), (0.36, 0.19)], 0.02)).bare());
    v.push(coat(0x14131C, poly(&[(0.55, 0.32), (0.70, 0.32), (0.67, 0.20), (0.58, 0.20)], 0.02)).bare());
    v.push(coat(0x9BE8FF, limb((0.37, 0.28), (0.41, 0.22), 0.014, 0.014)).bare());
    v.push(coat(0x9BE8FF, limb((0.59, 0.28), (0.62, 0.23), 0.014, 0.014)).bare());
    v.push(coat(0x7A2B42, limb((0.42, -0.02), (0.54, -0.05), 0.018, 0.018)).bare());
    v.push(coat(0x7A2B42, limb((0.54, -0.05), (0.64, 0.0), 0.018, 0.018)).bare());
    v
}

/// Feathers that fan out from the shoulder, which is at the bottom in the middle.
fn wing(inks: [u32; 3], long: f32, n: usize) -> Vec<Coat> {
    let mut v = vec![];
    for (row, (ink, k)) in inks.into_iter().zip([1.0, 0.74, 0.48]).enumerate() {
        for i in 0..n {
            let a = 0.95 - 1.15 * i as f32 / (n - 1) as f32;
            let to = vec2(-a.sin() * 0.85, a.cos()) * long * k * (1.0 - 0.10 * i as f32 / n as f32);
            let root = vec2(0.10 - 0.06 * i as f32, -0.78);
            let fat = 0.115 - 0.015 * row as f32;
            v.push(coat(ink, Limb(root, root + to, 0.07, fat)).line(0.035));
        }
    }
    v.push(coat(inks[2], limb((0.0, -0.74), (0.12, -0.42), 0.13, 0.10)).line(0.035));
    v
}

fn eagle() -> Vec<Coat> {
    let (brown, gold) = (0xA9611B, 0xFFC84A);
    vec![
        coat(0xFFF3DC, poly(&[(-0.45, 0.02), (-0.92, 0.16), (-0.98, -0.02), (-0.94, -0.20), (-0.45, -0.12)], 0.03)),
        coat(0xFFB020, limb((-0.05, -0.28), (-0.16, -0.50), 0.05, 0.04)).line(0.03),
        coat(0xFFB020, limb((0.10, -0.28), (0.0, -0.50), 0.05, 0.04)).line(0.03),
        coat(brown, Oval(vec2(-0.08, -0.05), vec2(0.52, 0.25), 0.06)).shade(0.25),
        coat(gold, Oval(vec2(0.10, -0.16), vec2(0.28, 0.09), 0.12)).thin(0.75),
        coat(0xFFFAF0, limb((0.34, 0.06), (0.56, 0.18), 0.19, 0.19)).shade(0.08),
        coat(0xFFB020, poly(&[(0.68, 0.24), (0.88, 0.18), (0.92, 0.02), (0.82, 0.08), (0.68, 0.08)], 0.025)),
        coat(0x17131C, oval(0.60, 0.21, 0.045, 0.05)).bare(),
        coat(0xFFFFFF, oval(0.615, 0.225, 0.015, 0.015)).bare(),
        // Nobody looks as stern.
        coat(0x17131C, limb((0.48, 0.32), (0.68, 0.26), 0.026, 0.018)).bare(),
    ]
}

fn albatross() -> Vec<Coat> {
    vec![
        coat(0x46536B, poly(&[(-0.50, 0.04), (-0.94, 0.12), (-0.96, -0.08), (-0.50, -0.14)], 0.03)),
        // A scarf that flies behind, for the cold up there.
        coat(0xE5322D, poly(&[(0.30, 0.10), (-0.10, 0.34), (-0.20, 0.22), (0.24, -0.02)], 0.03)),
        coat(0xFFFFFF, oval(-0.10, -0.06, 0.56, 0.26)).shade(0.18),
        coat(0xFFFFFF, limb((0.34, 0.04), (0.52, 0.14), 0.19, 0.20)).shade(0.06),
        coat(0xE5322D, limb((0.34, 0.20), (0.44, -0.14), 0.07, 0.07)),
        coat(0xFFB77A, poly(&[(0.66, 0.20), (0.94, 0.12), (0.97, 0.0), (0.90, 0.03), (0.66, 0.04)], 0.025)),
        // And glasses like the pilots of old.
        coat(0x5A3A22, limb((0.34, 0.25), (0.70, 0.20), 0.035, 0.035)).bare(),
        coat(0x8BE0FF, oval(0.60, 0.19, 0.105, 0.095)).line(0.05),
        coat(0xFFFFFF, oval(0.57, 0.22, 0.03, 0.025)).bare(),
    ]
}

fn duck() -> Vec<Coat> {
    vec![
        coat(0xFFC400, poly(&[(-0.55, -0.02), (-0.86, 0.30), (-0.62, -0.30)], 0.06)),
        coat(0xFFD21F, oval(-0.05, -0.32, 0.66, 0.42)).shade(0.28),
        coat(0xFFC400, Oval(vec2(-0.16, -0.26), vec2(0.30, 0.19), 0.25)).line(0.03),
        coat(0xFFD21F, oval(0.26, 0.30, 0.38, 0.36)).shade(0.12),
        coat(0xFF7A1A, poly(&[(0.58, 0.34), (0.92, 0.28), (0.90, 0.16), (0.58, 0.14)], 0.04)),
        coat(0x17131C, oval(0.38, 0.42, 0.065, 0.085)).bare(),
        coat(0xFFFFFF, oval(0.40, 0.46, 0.025, 0.03)).bare(),
        coat(0xFFFFFF, Oval(vec2(0.12, 0.50), vec2(0.13, 0.06), 0.6)).thin(0.7),
        coat(0xFFFFFF, Oval(vec2(-0.30, -0.06), vec2(0.18, 0.05), 0.35)).thin(0.45),
    ]
}

fn saucer() -> Vec<Coat> {
    let mut v = vec![
        coat(0x9FF5D8, oval(0.0, 0.14, 0.40, 0.42)).shade(0.10),
        // Somebody waves.
        coat(0x5FD068, limb((0.16, 0.10), (0.27, 0.32), 0.035, 0.045)).line(0.02),
        coat(0x5FD068, oval(-0.02, 0.20, 0.19, 0.22)).line(0.03),
        coat(0x17131C, Oval(vec2(-0.10, 0.22), vec2(0.05, 0.085), 0.35)).bare(),
        coat(0x17131C, Oval(vec2(0.07, 0.22), vec2(0.05, 0.085), -0.35)).bare(),
        coat(0x17131C, limb((-0.05, 0.08), (0.03, 0.08), 0.012, 0.012)).bare(),
        coat(0xFFFFFF, Oval(vec2(-0.22, 0.38), vec2(0.04, 0.12), -0.5)).thin(0.7),
        coat(0xB9C4DA, oval(0.0, -0.14, 0.92, 0.24)).shade(0.45),
        coat(0x8792B0, oval(0.0, -0.06, 0.52, 0.10)).line(0.03),
    ];
    for (i, ink) in [0xFFE14A, 0xFF5A7A, 0x5AE0FF, 0xFFE14A, 0xFF5A7A].into_iter().enumerate() {
        let x = -0.64 + 0.32 * i as f32;
        v.push(coat(ink, oval(x, -0.20 - 0.05 * (1.0 - (x / 0.64).powi(2)), 0.065, 0.055)).line(0.025));
    }
    v
}

fn mirror() -> Vec<Coat> {
    let mut v = vec![coat(0x8A94AE, oval(0.0, -0.06, 0.80, 0.80)), coat(0xC8CEDD, limb((0.0, 0.78), (0.0, 0.88), 0.09, 0.06))];
    let inks = [0xFFFFFF, 0xBFD4FF, 0xFFC7EC, 0xCFFFF0, 0x8FA0C8, 0xFFF0B8, 0x6F7CA6];
    for j in 0..11 {
        let (y0, y1) = (-0.78 + 1.56 * j as f32 / 11.0, -0.78 + 1.56 * (j as f32 + 1.0) / 11.0);
        let wide = |y: f32| (0.78f32 * 0.78 - y * y).max(0.0).sqrt();
        for i in 0..11 {
            let x = |i: usize, y: f32| wide(y) * ((i as f32 / 11.0 - 0.5) * PI).sin();
            let g = 0.008;
            let quad = [(x(i, y0) + g, y0 + g), (x(i + 1, y0) - g, y0 + g), (x(i + 1, y1) - g, y1 - g), (x(i, y1) + g, y1 - g)];
            let ink = inks[(i * 5 + j * 3 + i * j) % inks.len()];
            v.push(coat(ink, poly(&quad.map(|(x, y)| (x, y - 0.06)), 0.0)).bare());
        }
    }
    v
}

fn bird() -> Vec<Coat> {
    vec![
        coat(0xE6E6F0, poly(&[(-0.40, 0.0), (-0.88, 0.22), (-0.84, -0.04)], 0.05)).line(0.06),
        coat(0xFFFFFF, oval(-0.05, -0.05, 0.54, 0.44)).line(0.07).shade(0.15),
        coat(0xFFFFFF, oval(0.34, 0.22, 0.34, 0.32)).line(0.07),
        coat(0xFFFFFF, oval(0.12, 0.08, 0.36, 0.30)).bare(),
        coat(0xFF8A1F, poly(&[(0.64, 0.28), (0.94, 0.18), (0.64, 0.10)], 0.03)).line(0.06),
        coat(0x17131C, oval(0.42, 0.28, 0.07, 0.085)).bare(),
        coat(0xFFFFFF, oval(0.445, 0.315, 0.025, 0.03)).bare(),
    ]
}

fn crown() -> Vec<Coat> {
    vec![
        coat(
            0xFFC928,
            poly(&[(-0.66, -0.50), (-0.80, 0.34), (-0.36, -0.02), (0.0, 0.60), (0.36, -0.02), (0.80, 0.34), (0.66, -0.50)], 0.03),
        )
        .line(0.07)
        .shade(0.25),
        coat(0xE5322D, oval(0.0, -0.26, 0.11, 0.12)).line(0.04),
        coat(0x2E8BFF, oval(-0.40, -0.28, 0.08, 0.09)).line(0.04),
        coat(0x2E8BFF, oval(0.40, -0.28, 0.08, 0.09)).line(0.04),
    ]
}

fn heart() -> Vec<Coat> {
    let v = (0..40).map(|i| {
        let a = i as f32 / 40.0 * TAU;
        let (s, c) = a.sin_cos();
        vec2(16.0 * s.powi(3), 13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos() + 2.5) / 20.5
    });
    vec![coat(0xFFFFFF, Poly(v.collect(), 0.0)).line(0.07).shade(0.15)]
}

fn note() -> Vec<Coat> {
    vec![
        coat(0xFFFFFF, limb((0.18, -0.48), (0.18, 0.62), 0.07, 0.07)).line(0.07),
        coat(0xFFFFFF, poly(&[(0.18, 0.66), (0.62, 0.34), (0.56, 0.06), (0.18, 0.32)], 0.04)).line(0.07),
        coat(0xFFFFFF, Oval(vec2(-0.08, -0.50), vec2(0.34, 0.24), 0.35)).line(0.07),
        coat(0xFFFFFF, limb((0.18, -0.40), (0.18, 0.60), 0.06, 0.06)).bare(),
    ]
}

fn flame() -> Vec<Coat> {
    let drop = |k: f32, y: f32| {
        let v = (0..36).map(|i| {
            let a = i as f32 / 36.0 * TAU;
            let (s, c) = a.sin_cos();
            // Round below, and it licks to one side above.
            let x = s * (1.0 - c).max(0.0).sqrt() * 0.60;
            let up = c * 0.86;
            vec2((x + 0.10 * (up * 3.0).sin() * (up + 1.0) * 0.5) * k, up * k + y)
        });
        Poly(v.collect(), 0.0)
    };
    vec![
        coat(0xFF4A12, drop(1.0, 0.0)).bare(),
        coat(0xFF9A1A, drop(0.74, -0.20)).bare(),
        coat(0xFFE34A, drop(0.48, -0.38)).bare(),
        coat(0xFFFFF0, drop(0.24, -0.58)).bare(),
    ]
}

fn ball() -> Vec<Coat> {
    let mut v = vec![coat(0xFFFFFF, oval(0.0, 0.0, 0.84, 0.84)).line(0.07).shade(0.20)];
    for j in -3i32..=3 {
        for i in -3i32..=3 {
            let p = vec2(i as f32 * 0.24 + if j % 2 == 0 { 0.0 } else { 0.12 }, j as f32 * 0.21);
            if p.length() < 0.70 {
                v.push(coat(0xC3CAD8, oval(p.x, p.y, 0.062, 0.062 * (1.0 - p.y.abs() * 0.4))).bare());
            }
        }
    }
    v
}

fn puff() -> Vec<Coat> {
    let v = [
        (0.0, 0.0, 0.46),
        (-0.40, -0.06, 0.34),
        (0.42, -0.04, 0.32),
        (-0.18, 0.34, 0.34),
        (0.24, 0.32, 0.32),
        (0.06, -0.34, 0.34),
    ];
    let all = |line: f32| v.map(|(x, y, r)| coat(0xFFFFFF, oval(x, y, r, r)).line(line));
    all(0.06).into_iter().chain(all(0.0)).chain([coat(0xB9CBE8, oval(0.02, -0.30, 0.44, 0.22)).thin(0.45)]).collect()
}

/// Lays the coats over one another. Colour and alpha in the eye's own steps.
fn lay(coats: &[Coat], p: Vec2, soft: f32) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    let mut put = |ink: [f32; 3], a: f32| {
        if a <= 0.0 {
            return;
        }
        let whole = a + out[3] * (1.0 - a);
        for i in 0..3 {
            out[i] = (ink[i] * a + out[i] * out[3] * (1.0 - a)) / whole;
        }
        out[3] = whole;
    };
    for c in coats {
        let d = c.form.off(p);
        let cover = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
        if c.line > 0.0 {
            put(DARK, cover(d - c.line));
        }
        let dark = 1.0 - c.shade * (0.5 - p.y * 0.7).clamp(0.0, 1.0);
        put(c.ink.map(|v| v * dark), cover(d) * c.alpha);
    }
    out
}

fn bytes(c: [f32; 4]) -> [u8; 4] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

fn image(side: usize, data: Vec<u8>) -> Image {
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// All cells in one picture, so that all of it is one thing to draw.
pub fn sheet() -> Image {
    let mut data = vec![0u8; SIDE * SIDE * 4];
    let mut cell = |c: Cell, f: &dyn Fn(Vec2, f32) -> [f32; 4]| {
        let n = c.2 as usize * SIDE / 8;
        for y in 0..n {
            for x in 0..n {
                let p = vec2(x as f32 + 0.5, n as f32 - y as f32 - 0.5) * 2.0 / n as f32 - 1.0;
                let i = ((c.1 as usize * SIDE / 8 + y) * SIDE + c.0 as usize * SIDE / 8 + x) * 4;
                data[i..i + 4].copy_from_slice(&bytes(f(p, 3.0 / n as f32)));
            }
        }
    };
    let drawn: [(Cell, Vec<Coat>); 19] = [
        (PIG, pig()),
        (WING, wing([0xFFFFFF, 0xEAF4FF, 0xFFFFFF], 1.38, 6)),
        (EAGLE, eagle()),
        (EAGLE_WING, wing([0x7A3F10, 0xC47A22, 0xFFC84A], 1.55, 7)),
        (ALBATROSS, albatross()),
        (ALBATROSS_WING, wing([0x46536B, 0xDDE6F4, 0xFFFFFF], 1.52, 6)),
        (DUCK, duck()),
        (SAUCER, saucer()),
        (MIRROR, mirror()),
        (BIRD, bird()),
        (BIRD_WING, wing([0xFFFFFF, 0xF0F0FA, 0xFFFFFF], 1.35, 4)),
        (STAR, vec![coat(0xFFFFFF, star(5, 0.78, 0.50, PI / 2.0, 0.07)).line(0.08).shade(0.12)]),
        (CROWN, crown()),
        (HEART, heart()),
        (NOTE, note()),
        (FLAME, flame()),
        (BALL, ball()),
        (PUFF, puff()),
        (PLAIN, vec![]),
    ];
    for (c, coats) in &drawn {
        // A little smaller than the cell. Wings stay where their shoulder is.
        let (root, k) =
            if [WING, EAGLE_WING, ALBATROSS_WING, BIRD_WING].contains(c) { (vec2(0.0, -0.78), 1.16) } else { (Vec2::ZERO, 1.1) };
        cell(*c, &|p, soft| if *c == PLAIN { [1.0; 4] } else { lay(coats, root + (p - root) * k, soft) });
    }
    let smooth = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    cell(DOT, &|p, _| [1.0, 1.0, 1.0, smooth((0.98 - p.length()) / 0.90)]);
    // Four long points and a bright middle.
    cell(SPARK, &|p, _| {
        let q = p.abs() * 1.02;
        let arm = |a: f32, b: f32| smooth(1.0 - a) * smooth(1.0 - b * (9.0 + 26.0 * a));
        let a = (arm(q.x, q.y) + arm(q.y, q.x) + smooth(1.0 - p.length() * 3.2)).min(1.0);
        [1.0, 1.0, 1.0, a]
    });
    image(SIDE, data)
}

/// What stands behind a word: its dark and white edge, and the part inside that takes a colour.
pub struct Shape {
    pub rim: Image,
    pub fill: Image,
}

pub const SHAPES: usize = 3;

pub fn shape(n: usize) -> Shape {
    let form = match n {
        // Sharp points of two lengths.
        0 => Poly(
            (0..32)
                .map(|i| {
                    let r = if i % 2 == 1 { 0.56 } else { [0.90, 0.74, 0.84, 0.70][i / 2 % 4] };
                    Vec2::from_angle(i as f32 / 32.0 * TAU + 0.1) * r
                })
                .collect(),
            0.0,
        ),
        // A cloud.
        1 => Poly(
            (0..180)
                .map(|i| {
                    let a = i as f32 / 180.0 * TAU;
                    Vec2::from_angle(a) * (0.66 + 0.16 * (a * 5.0).sin().abs())
                })
                .collect(),
            0.0,
        ),
        // Many short ones, like a seal.
        _ => star(18, 0.86, 0.76, 0.0, 0.0),
    };
    let soft = 3.0 / BURST as f32;
    let (mut rim, mut fill) = (vec![0u8; BURST * BURST * 4], vec![0u8; BURST * BURST * 4]);
    for y in 0..BURST {
        for x in 0..BURST {
            let p = vec2(x as f32 + 0.5, BURST as f32 - y as f32 - 0.5) * 2.0 / BURST as f32 - 1.0;
            let (d, i) = (form.off(p), (y * BURST + x) * 4);
            let cover = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
            let white = cover(d - 0.02);
            let c = [0, 1, 2].map(|i| DARK[i] + (1.0 - DARK[i]) * white);
            rim[i..i + 4].copy_from_slice(&bytes([c[0], c[1], c[2], cover(d - 0.06)]));
            // Printed dots that grow towards the edge, as in an old comic.
            let q = Vec2::from_angle(0.5).rotate(p) * 15.0;
            let near = (q - q.floor() - 0.5).length();
            let dots = 1.0 - 0.30 * ((p.length() * 0.62 - near) * 6.0).clamp(0.0, 1.0);
            fill[i..i + 4].copy_from_slice(&bytes([dots, dots, dots, cover(d + 0.035)]));
        }
    }
    Shape { rim: image(BURST, rim), fill: image(BURST, fill) }
}

/// The part of the picture that one cell takes.
#[allow(dead_code)]
pub fn area(c: Cell) -> Rect {
    let s = SIDE as f32 / 8.0;
    Rect::new(c.0 as f32 * s, c.1 as f32 * s, (c.0 + c.2) as f32 * s, (c.1 + c.2) as f32 * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody is in their cell, and nobody reaches over its edge.
    #[test]
    fn all_cartoons_are_drawn() {
        let sheet = sheet();
        let data = sheet.data.as_ref().unwrap();
        if let Ok(to) = std::env::var("WOW_SHEET") {
            std::fs::write(to, data).unwrap();
        }
        let alpha = |x: usize, y: usize| data[(y * SIDE + x) * 4 + 3];
        let all = [
            PIG,
            WING,
            EAGLE,
            EAGLE_WING,
            ALBATROSS,
            ALBATROSS_WING,
            DUCK,
            SAUCER,
            MIRROR,
            BIRD,
            BIRD_WING,
            STAR,
            SPARK,
            CROWN,
            HEART,
            NOTE,
            FLAME,
            BALL,
            PUFF,
            DOT,
        ];
        for c in all {
            let r = area(c);
            let (x0, y0, n) = (r.min.x as usize, r.min.y as usize, r.width() as usize);
            let seen = (0..n * n).filter(|i| alpha(x0 + i % n, y0 + i / n) > 200).count();
            assert!(seen * 60 > n * n, "{c:?} is empty: {seen}");
            let edge = (0..n).any(|i| {
                [alpha(x0 + i, y0), alpha(x0 + i, y0 + n - 1), alpha(x0, y0 + i), alpha(x0 + n - 1, y0 + i)]
                    .iter()
                    .any(|a| *a > 9)
            });
            assert!(!edge, "{c:?} is cut off");
        }
    }
}
