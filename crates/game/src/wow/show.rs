// SPDX-License-Identifier: Apache-2.0
//! What the effects look like. Each is a picture of its age and its seed: nothing is kept from one frame to the next, so
//! the next shot can end all of it at once.

use super::ink::*;
use crate::fx::{BALL as BALL_SIZE, Strip};
use bevy::prelude::*;
use fairwhirl_core::wow::{Bird, Feat, Step, Verdict};
use std::f32::consts::{PI, TAU};

/// From where it is seen, and how much of it a device can draw.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Half the picture, a metre away.
    pub half: Vec2,
    /// Share of the flying bits.
    pub few: f32,
    pub calm: bool,
    /// The ball on its way: nothing that flies about hides it.
    pub ball: Option<Vec3>,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

impl Look<'_> {
    /// How much is left of something at `p`, `r` in size, that may be before the ball or close about it.
    fn clear(&self, p: Vec3, r: f32) -> f32 {
        let Some(ball) = self.ball else { return 1.0 };
        let ahead = self.up.cross(self.right);
        let [(a, far), (b, near)] = [ball, p].map(|p| {
            let (v, deep) = (p - self.eye, (p - self.eye).dot(ahead).max(0.1));
            (Vec2::new(v.dot(self.right), v.dot(self.up)) / deep, deep)
        });
        // What flies just behind it would crowd it as much.
        if near > far + r + 3.0 { 1.0 } else { ease((a.distance(b) - r / near * 0.8) / (self.half.y * 0.09)) }
    }
}

/// What flies about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    Stars,
    Hearts,
    Notes,
    Ducks,
    Balls,
    Sparks,
    Paper,
    Flames,
    All,
}

impl Mix {
    /// The cartoon, its colour, and its size against the others.
    fn bit(self, n: u32, tint: Vec3) -> (Cell, Vec3, f32) {
        let bright = rainbow(n as f32 * 0.137);
        match self {
            Mix::Stars => (STAR, if n.is_multiple_of(3) { tint } else { GOLD.lerp(bright, 0.35) }, 1.0),
            Mix::Hearts => (HEART, if n.is_multiple_of(2) { PINK } else { bright }, 1.05),
            Mix::Notes => (NOTE, bright, 1.25),
            Mix::Ducks => (DUCK, Vec3::ONE, 2.0),
            Mix::Balls => (BALL, Vec3::ONE, 1.0),
            Mix::Sparks => (SPARK, GOLD.lerp(Vec3::ONE, unit(n, 77)) * 1.7, 1.1),
            Mix::Paper => (PLAIN, bright, 0.45),
            Mix::Flames => (FLAME, Vec3::ONE, 1.3),
            Mix::All => {
                [Mix::Stars, Mix::Ducks, Mix::Hearts, Mix::Paper, Mix::Notes, Mix::Sparks][n as usize % 6].bit(n / 6, tint)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// So many rings that run away over the grass.
    Ring(u8),
    Rays,
    Spray(Mix, u16),
    Fountain(Mix, u16),
    /// The same behind somebody: it spreads to both sides, and away.
    Spring(Mix, u16),
    Beam,
    Target,
    Parade(Cell, u8),
    Saucer,
    Flock(u8),
    Soar(Bird),
    Pigs(u8),
    Heaven,
    Shells(u8),
    Bolts,
    Twister(Mix, u16),
    Disco,
    Crown,
    /// It rains them, far and wide.
    Rain(Mix, u16),
    /// The way of a putt, lit from its start to the hole.
    Path,
}

/// One part of a show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub act: Act,
    pub at: Vec3,
    /// Level: where the ball goes, or across the picture for what flies by.
    pub dir: Vec3,
    pub wait: f32,
    pub life: f32,
    pub size: f32,
    pub seed: u32,
    pub tint: Vec3,
}

const GOLD: Vec3 = Vec3::new(1.0, 0.78, 0.12);
const PINK: Vec3 = Vec3::new(1.0, 0.25, 0.50);

fn unit(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).rotate_left(13);
    h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 13)).wrapping_mul(0x27D4_EB2F);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 0xFF_FFFF as f32
}
/// From -1 to 1.
fn both(a: u32, b: u32) -> f32 {
    unit(a, b) * 2.0 - 1.0
}

pub fn rainbow(h: f32) -> Vec3 {
    let f = |k: f32| ((h + k).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0;
    Vec3::new(f(0.0), f(2.0 / 3.0), f(1.0 / 3.0)).clamp(Vec3::splat(0.08), Vec3::ONE)
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Fast at first.
fn out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}
/// Comes in, stays, and goes, by the share of its time.
fn stay(k: f32, a: f32, b: f32) -> f32 {
    ease(k / a) * ease((1.0 - k) / b)
}
/// Lands with a bounce.
fn bounce(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    match x {
        x if x < 0.5 => 1.0 - 4.0 * x * x,
        x if x < 0.8 => 0.28 * (1.0 - ((x - 0.65) / 0.15).powi(2)),
        x => 0.07 * (1.0 - ((x - 0.9) / 0.1).powi(2)),
    }
}

fn colour(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

struct Pen<'a> {
    s: &'a mut Strip,
    l: &'a Look<'a>,
}

impl Pen<'_> {
    /// A cartoon that faces the camera, half so wide and high, turned by `roll`.
    fn card(&mut self, at: Vec3, half: Vec2, roll: f32, c: Cell, mirrored: bool, mut ink: [f32; 4]) {
        ink[3] *= self.l.clear(at, half.max_element());
        // A plain square right before the lens looks like a hole in the picture.
        if c == PLAIN {
            let deep = (at - self.l.eye).dot(self.l.up.cross(self.l.right)).max(0.1);
            ink[3] *= 1.0 - ease((half.max_element() / deep / self.l.half.y - 0.06) / 0.06);
        }
        if ink[3] <= 0.004 {
            return;
        }
        let (sin, cos) = roll.sin_cos();
        let (x, y) = ((self.l.right * cos + self.l.up * sin) * half.x, (self.l.up * cos - self.l.right * sin) * half.y);
        self.s.quad([at - x + y, at + x + y, at - x - y, at + x - y], c.uv(mirrored), ink);
    }
    fn plain(&mut self, p: [Vec3; 4], ink: [f32; 4]) {
        if ink[3] > 0.004 {
            self.s.quad(p, PLAIN.middle(), ink);
        }
    }
    /// Soft to both sides, full along its middle.
    fn soft(&mut self, p: [Vec3; 4], ink: [f32; 4]) {
        let [a, b, c, _] = DOT.uv(false);
        let mid = (a[1] + c[1]) * 0.5;
        self.s.quad(p, [[a[0], mid], [b[0], mid], [a[0], mid], [b[0], mid]], ink);
    }
    /// With an own colour at each corner.
    fn shaded(&mut self, p: [Vec3; 4], ink: [[f32; 4]; 4]) {
        self.s.shaded(p, PLAIN.middle(), ink);
    }
    fn ground(&self, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, (self.l.ground)(x, z) + 0.035, z)
    }
    /// The same, `r` from a place that is so high: it does not go down into a bunker, but lies over it.
    fn over(&self, mid: f32, r: f32, x: f32, z: f32) -> Vec3 {
        let p = self.ground(x, z);
        p.with_y(p.y.max(mid - 0.04 - 0.15 * r))
    }
    /// A band that lies on the grass.
    fn band(&mut self, at: Vec3, from: f32, to: f32, ink: impl Fn(f32) -> [f32; 4]) {
        let n = if self.l.few < 0.5 { 24 } else { 44 };
        let mid = self.ground(at.x, at.z).y;
        let mut edge: Vec<[Vec3; 2]> = (0..=n)
            .map(|i| {
                let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
                let [a, m, b] = [from, (from + to) * 0.5, to].map(|r| self.over(mid, r, at.x + c * r, at.z + s * r));
                let lift = Vec3::Y * (m.y - (a.y + b.y) * 0.5).max(0.0);
                [a + lift, b + lift]
            })
            .collect();
        // No corner of the ground looks through it.
        for i in 1..n {
            for k in 0..2 {
                edge[i][k].y = edge[i][k].y.max((edge[i - 1][k].y + edge[i + 1][k].y) * 0.5);
            }
        }
        for (i, w) in edge.windows(2).enumerate() {
            self.plain([w[0][1], w[1][1], w[0][0], w[1][0]], ink(i as f32 / n as f32));
        }
    }
    fn spot(&mut self, at: Vec3, r: f32, ink: [f32; 4]) {
        let mid = self.ground(at.x, at.z).y;
        let p = [[-r, -r], [r, -r], [-r, r], [r, r]].map(|[x, z]| self.over(mid, r, at.x + x, at.z + z));
        let lift = Vec3::Y * (mid - p.iter().map(|p| p.y).sum::<f32>() * 0.25).max(0.0);
        self.s.quad(p.map(|p| p + lift), DOT.uv(false), ink);
    }
    /// Lightning: one line without joints, soft to both sides, with half its width and how much there is of it at each
    /// knot. It ends in a point.
    fn bolt(&mut self, knots: &[(Vec3, f32, f32)]) {
        let last = knots.len().saturating_sub(1);
        let [a, b, c, _] = DOT.uv(false);
        let mid = (a[1] + c[1]) * 0.5;
        let uv = [[a[0], mid], [b[0], mid], [a[0], mid], [b[0], mid]];
        for (wide, ink, much) in [(5.5, Vec3::new(0.2, 0.45, 1.0), 0.6), (1.7, Vec3::new(1.0, 0.97, 0.7) * 1.8, 1.0)] {
            let side = |i: usize| {
                let (p, w, a) = knots[i];
                let way = knots[(i + 1).min(last)].0 - knots[i.saturating_sub(1)].0;
                let w = if i == last { 0.1 } else { 1.0 } * w * wide;
                (p, way.cross(self.l.eye - p).normalize_or(self.l.right) * w, colour(ink, a * much))
            };
            for i in 0..last {
                let ((p, x, e), (q, y, f)) = (side(i), side(i + 1));
                self.s.shaded([p - x, p + x, q - y, q + y], uv, [e, e, f, f]);
            }
        }
    }
    /// Somebody with wings. They show the side to which they fly.
    #[allow(clippy::too_many_arguments)]
    fn flyer(&mut self, at: Vec3, half: f32, way: Vec3, beat: f32, tilt: f32, who: (Cell, Cell), root: Vec2, ink: [f32; 4]) {
        let left = way.dot(self.l.right) < 0.0;
        let side = if left { -1.0 } else { 1.0 };
        let roll = tilt * side;
        let turn = |v: Vec2| {
            let v = Vec2::from_angle(roll).rotate(Vec2::new(v.x * side, v.y)) * half;
            self.l.right * v.x + self.l.up * v.y
        };
        let wing = half * 0.95;
        let flap = |b: f32| {
            let h = b.sin() * 0.85 + 0.15;
            let arm = turn(Vec2::new(0.0, h * 0.78 * 0.95));
            (arm, Vec2::new(wing, wing * h))
        };
        let shoulder = turn(root);
        let (far, size) = flap(beat - 0.35);
        let dark = [ink[0] * 0.78, ink[1] * 0.78, ink[2] * 0.82, ink[3]];
        self.card(at + shoulder + turn(Vec2::new(0.16, 0.05)) + far, size, roll, who.1, left, dark);
        self.card(at, Vec2::splat(half), roll, who.0, left, ink);
        let (near, size) = flap(beat);
        self.card(at + shoulder + near, size, roll, who.1, left, ink);
    }
}

/// Draws one part. `gone` is how much of it the next shot has taken away already.
pub fn draw(p: &Piece, age: f32, gone: f32, path: &[Vec3], l: &Look, s: &mut Strip) {
    let age = age - p.wait;
    if age < 0.0 || age > p.life || gone >= 1.0 {
        return;
    }
    let k = age / p.life;
    // With less motion it is a picture that comes and goes softly.
    let (t, soft) = if l.calm { (p.life * 0.42, stay(k, 0.3, 0.4)) } else { (age, 1.0) };
    let k = if l.calm { 0.42 } else { k };
    let a = soft * (1.0 - gone);
    let far = p.at.distance(l.eye);
    // Far away it is larger, or nobody would see it.
    // An upright picture is narrow.
    let size = p.size * (far / 13.0).clamp(0.55, 7.0) * (l.half.x / 0.4).clamp(0.68, 1.0);
    let some = |n: u16| ((n as f32 * l.few * if l.calm { 0.4 } else { 1.0 }).ceil() as u32).max(3);
    let mut pen = Pen { s, l };
    let up = Vec3::Y;
    match p.act {
        Act::Ring(n) => {
            for i in 0..n {
                let q = t - i as f32 * 0.16;
                let k = q / (p.life - n as f32 * 0.16).max(0.3);
                if !(0.0..1.0).contains(&k) {
                    continue;
                }
                let r = size * (0.25 + 2.6 * out(k)) * (1.0 + i as f32 * 0.12);
                let (wide, a) = (size * 0.34 * (1.0 - k * 0.7), a * (1.0 - k).powf(0.8) * 0.85);
                pen.band(p.at, (r - wide).max(0.03), r, |u| {
                    colour(
                        if n > 1 {
                            rainbow(u * 2.0 + t * 0.6 + i as f32 * 0.2)
                        } else if ((u * 14.0) as u32).is_multiple_of(2) {
                            p.tint * 1.2
                        } else {
                            GOLD
                        } * 1.25,
                        a,
                    )
                });
            }
        }
        Act::Rays => {
            let n = 16;
            let (grow, a) = (out(k * 2.6), a * stay(k, 0.06, 0.55) * 0.62);
            for i in 0..n {
                let (w, turn) = (TAU / n as f32 * 0.27, i as f32 / n as f32 * TAU + t * 0.5 + p.seed as f32);
                let long = size * (1.5 + 0.9 * unit(p.seed, i) + 0.25 * (t * 9.0 + i as f32 * 2.0).sin()) * grow;
                // Open in the middle, where the ball is.
                let inner = size * 0.42 * (0.4 + grow);
                let at = |a: f32, r: f32| p.at + (l.right * a.cos() + l.up * a.sin()) * r;
                let c = if i % 2 == 0 { GOLD * 1.5 } else { p.tint.lerp(Vec3::ONE, 0.3) * 1.3 };
                let long = inner + long;
                pen.plain(
                    [at(turn - w, long), at(turn + w, long), at(turn - w * 0.4, inner), at(turn + w * 0.4, inner)],
                    colour(c, a),
                );
            }
        }
        Act::Spray(mix, n) => {
            for i in 0..some(n) {
                let q = p.seed.wrapping_add(i * 31);
                let round = Vec3::new(both(q, 1), 0.0, both(q, 2)).normalize_or(Vec3::X) * (0.4 + unit(q, 3));
                let v = round * 2.6 * size + up * (3.4 + 3.4 * unit(q, 4)) * size.sqrt() * 1.2 + p.dir * 1.4 * size;
                let mut at = p.at + v * t - up * 4.3 * t * t;
                at.y = at.y.max((l.ground)(at.x, at.z) + 0.05);
                let (c, ink, big) = mix.bit(q, p.tint);
                let shrink = ease((1.0 - k) / 0.35);
                let roll = both(q, 5) * (1.0 + t * if c == DUCK { 1.5 } else { 7.0 });
                pen.card(
                    at,
                    Vec2::splat(0.115 * size * big * (0.7 + 0.6 * unit(q, 6)) * shrink),
                    roll,
                    c,
                    unit(q, 7) < 0.5,
                    colour(ink, a),
                );
            }
        }
        Act::Fountain(mix, n) | Act::Spring(mix, n) => {
            let n = some(n);
            let air = 1.5;
            for i in 0..n {
                let q = p.seed.wrapping_add(i * 17);
                let t = t - i as f32 / n as f32 * (p.life - air).max(0.2);
                if !(0.0..air).contains(&t) {
                    continue;
                }
                let high = size.sqrt() * (5.4 + 2.2 * unit(q, 1));
                let side = match p.act {
                    Act::Spring(..) => p.dir * both(q, 2) * 1.5 + up.cross(p.dir) * unit(q, 3),
                    _ => Vec3::new(both(q, 2), 0.0, both(q, 3)),
                } * size.sqrt()
                    * 1.15;
                // To both sides of them, never between their legs.
                let start = if matches!(p.act, Act::Spring(..)) { p.dir * both(q, 2).signum() * 0.8 } else { Vec3::ZERO };
                // A great one opens like a flower, with the flag in its middle.
                let side = match p.act {
                    Act::Fountain(..) if p.size > 1.5 => side + l.right * both(q, 2).signum() * size.sqrt() * 0.75,
                    _ => side,
                };
                let at = p.at + start + side * t + up * (high * t - high / air * 1.06 * t * t);
                let (c, ink, big) = mix.bit(i, p.tint);
                let f = (t / 0.12).min(1.0) * ease((air - t) / 0.3);
                pen.card(
                    at,
                    Vec2::splat(0.13 * size * big * f),
                    both(q, 4) * (0.5 + t * 4.0),
                    c,
                    unit(q, 5) < 0.5,
                    colour(ink, a),
                );
            }
        }
        Act::Beam => {
            let to = (l.eye - p.at).with_y(0.0).normalize_or(Vec3::Z);
            let side = up.cross(to) * size * (0.55 + 0.05 * (t * 7.0).sin()) * ease(k * 8.0);
            // Bright along its middle and nothing at its edges, thinner the higher it gets.
            let (n, across) = (16, [(-1.0, 0.0), (-0.45, 0.35), (0.0, 1.0), (0.45, 0.35), (1.0, 0.0)]);
            for (wide, c, a) in [(1.5, p.tint.lerp(rainbow(t * 0.25), 0.5), a * 0.75), (0.7, Vec3::ONE * 1.3, a * 0.7)] {
                let dot = |i: u32, (x, much): (f32, f32)| {
                    let u = i as f32 / n as f32;
                    let at = p.at + up * u.powf(1.6) * 26.0 * size + side * wide * x * (1.0 + 0.6 * u);
                    (at, colour(c, a * much * (1.0 - u).powf(1.5) * stay(k, 0.08, 0.35)))
                };
                for i in 0..n {
                    for x in across.windows(2) {
                        let v = [dot(i, x[0]), dot(i, x[1]), dot(i + 1, x[0]), dot(i + 1, x[1])];
                        pen.shaded(v.map(|v| v.0), v.map(|v| v.1));
                    }
                }
            }
        }
        Act::Target => {
            let a = a * stay(k, 0.1, 0.35) * 0.55;
            for i in 0..5u8 {
                let pop = out((t - 0.09 * i as f32) / 0.3);
                let (r, w) = (size * (0.30 + 0.42 * i as f32), 0.42 * size * pop);
                let beat = 1.0 + 0.35 * (t * 8.0 - i as f32 * 1.1).sin();
                let c = if i % 2 == 0 { Vec3::new(1.0, 0.13, 0.16) } else { Vec3::ONE };
                pen.band(p.at, (r - 0.42 * size * 0.5).max(0.05), (r - 0.21 * size + w).max(0.06), |_| {
                    colour(c * beat.max(0.8), a * pop)
                });
            }
        }
        Act::Parade(who, n) => {
            for i in 0..n {
                let u = i as f32 / n as f32 * TAU - t * 1.1;
                let r = size * 1.5;
                let hop = (t * 7.0 + i as f32 * 0.9).sin().abs();
                let g = pen.ground(p.at.x + u.cos() * r, p.at.z + u.sin() * r);
                let half = 0.36 * size * stay(k, 0.12, 0.12);
                let way = Vec3::new(u.sin(), 0.0, -u.cos());
                let at = g + up * (half * 0.9 + hop * 0.32 * size);
                pen.card(
                    at,
                    Vec2::new(half, half * (0.9 + hop * 0.2)),
                    (hop - 0.5) * 0.25,
                    who,
                    way.dot(l.right) < 0.0,
                    colour(Vec3::ONE, a),
                );
            }
        }
        Act::Saucer => {
            let (come, go) = (out(k / 0.22), ease((k - 0.82) / 0.18));
            let sway = Vec3::new((t * 1.7).sin(), 0.25 * (t * 3.1).sin(), 0.0);
            let side = l.right.with_y(0.0).normalize_or(Vec3::X);
            // All of it is in the picture while it hangs there.
            let ahead = l.up.cross(l.right);
            let room = l.half.y * (p.at - l.eye).dot(ahead) * 0.8 - (p.at - l.eye).dot(l.up) - size;
            let high = (size * 2.5).min(room.max(size * 1.3));
            let at = p.at
                + up * (high + size * (7.0 * (1.0 - come) + 14.0 * go))
                + side * (sway.x * 0.35 * size - (1.0 - come) * 7.0 * size + go * 18.0 * size)
                + up * sway.y * 0.3 * size;
            // It is after the ball.
            let on = ease((k - 0.22) / 0.06) * ease((0.82 - k) / 0.06);
            let w = side * size;
            let hue = Vec3::new(0.45, 1.0, 0.55).lerp(rainbow(t * 0.4), 0.3) * 1.2;
            // Nothing at its sides and at its foot, where it lies on the grass as a pool.
            let (n, across) = (8, [(-1.0, 0.0), (-0.5, 0.75), (0.0, 1.0), (0.5, 0.75), (1.0, 0.0)]);
            let beam = |i: u32, (x, much): (f32, f32)| {
                let u = i as f32 / n as f32;
                (at.lerp(p.at, u) + w * x * (0.45 + 0.85 * u), colour(hue, a * on * much * 0.6 * (1.0 - ease((u - 0.45) / 0.55))))
            };
            for i in 0..n {
                for x in across.windows(2) {
                    let v = [beam(i, x[0]), beam(i, x[1]), beam(i + 1, x[0]), beam(i + 1, x[1])];
                    pen.shaded(v.map(|v| v.0), v.map(|v| v.1));
                }
            }
            pen.spot(p.at, size * 1.7, colour(hue, a * on * 0.6));
            for i in 0..5 {
                let u = (t * 0.7 + i as f32 / 5.0).fract();
                let q = at.lerp(p.at, 1.0 - u);
                let r = size * (1.1 - 0.65 * u);
                let turn = t * 5.0 + i as f32 * TAU / 5.0;
                pen.card(
                    q + side * turn.cos() * r * 0.7,
                    Vec2::splat(0.16 * size),
                    turn,
                    STAR,
                    false,
                    colour(hue, a * on * stay(u, 0.2, 0.2)),
                );
            }
            pen.card(at, Vec2::splat(1.35 * size), (t * 2.3).sin() * 0.14, SAUCER, false, colour(Vec3::ONE, a));
        }
        Act::Flock(n) => {
            for i in 0..n {
                let q = p.seed.wrapping_add(i as u32 * 7);
                let t = t - i as f32 * 0.07;
                if t < 0.0 {
                    continue;
                }
                let u = t * (1.5 + 0.5 * unit(q, 1)) + i as f32 / n as f32 * TAU;
                let r = size * (0.2 + 1.5 * out(t / 1.6));
                let at = p.at
                    + Vec3::new(u.cos() * r, size * (0.3 + 1.5 * out(t / 1.2) + 0.9 * t * k * k + 0.5 * unit(q, 2)), u.sin() * r);
                let half = 0.34 * size * (0.8 + 0.4 * unit(q, 3)) * stay(k, 0.06, 0.2);
                let way = Vec3::new(-u.sin(), 0.0, u.cos());
                let ink = colour(rainbow(i as f32 / n as f32).lerp(Vec3::ONE, 0.25), a);
                pen.flyer(at, half, way, t * 19.0 + i as f32, 0.15, (BIRD, BIRD_WING), Vec2::new(-0.05, 0.05), ink);
            }
        }
        Act::Soar(b) => {
            let (big, who, tail) = match b {
                Bird::Eagle => (0.25, (EAGLE, EAGLE_WING), GOLD),
                _ => (0.36, (ALBATROSS, ALBATROSS_WING), Vec3::new(0.55, 0.85, 1.0)),
            };
            // All of it is in the picture, whatever the lens and the screen.
            let ahead = l.up.cross(l.right);
            let deep = (p.at - l.eye).dot(ahead);
            // Behind the lens: it flies for those who look there.
            if deep < 2.0 {
                return;
            }
            let (mid, pic) = (l.eye + ahead * deep, l.half * deep);
            let half = (pic.y * big).min(pic.x * 0.45) * p.size;
            let way = |k: f32| {
                let x = k * 2.0 - 1.0;
                mid + l.right * x * (pic.x + half * 1.7) + l.up * pic.y * (0.28 + 0.3 * x * x)
            };
            let n = some(70);
            for i in 0..n {
                let back = k - i as f32 / n as f32 * 0.3;
                if back <= 0.0 {
                    break;
                }
                let q = p.seed.wrapping_add(i * 3 + (t * 20.0) as u32 * 97 * (!l.calm) as u32);
                let off = (l.right * both(q, 1) + l.up * both(q, 2)) * half * 0.45;
                let old = i as f32 / n as f32;
                let (c, ink) = if i % 4 == 0 { (STAR, rainbow(unit(q, 5))) } else { (SPARK, tail * 1.6) };
                pen.card(
                    way(back) + off,
                    Vec2::splat(half * 0.12 * (1.0 - old)),
                    old * 9.0,
                    c,
                    false,
                    colour(ink, a * (1.0 - old)),
                );
            }
            let x = k * 2.0 - 1.0;
            // It beats its wings on the way in and out, and glides past the flag.
            let beat = if x.abs() < 0.35 { 0.9 + 0.1 * (t * 3.0).sin() } else { t * 7.5 };
            pen.flyer(way(k), half, l.right, beat, x * 0.35, who, Vec2::new(-0.02, 0.10), colour(Vec3::ONE, a));
        }
        Act::Pigs(n) => {
            let side = p.dir;
            let deep = (p.at - l.eye).with_y(0.0).normalize_or(Vec3::Z);
            for i in (0..n).rev() {
                let q = p.seed.wrapping_add(i as u32 * 13);
                // They come one after the other, in a wedge, and some fly the other way.
                let back = i % 5 == 4;
                let u = (t / p.life * 1.9 - i as f32 * 0.9 / n as f32) * 2.0 - 1.0;
                if u.abs() > 1.15 {
                    continue;
                }
                let d = (i % 4) as f32;
                let side = if back { -side } else { side };
                let at = p.at
                    + side * u * size * 9.0
                    + deep * size * d * 2.0
                    + up * size * (1.6 + 1.5 * d + 0.9 * unit(q, 1) + 0.30 * (t * 3.0 + i as f32).sin());
                let half = size * (0.75 + 0.3 * unit(q, 2)) * ease((1.15 - u.abs()) / 0.2);
                pen.flyer(
                    at,
                    half,
                    side,
                    t * 13.0 + i as f32 * 1.3,
                    (t * 2.0 + i as f32).sin() * 0.16,
                    (PIG, WING),
                    Vec2::new(-0.12, 0.18),
                    colour(Vec3::ONE, a),
                );
            }
        }
        Act::Heaven => {
            let a = a * stay(k, 0.14, 0.3);
            let way = p.dir;
            let (d, side) = (6000.0, up.cross(way).normalize_or(Vec3::X));
            let mid = l.eye + way * d - up * 250.0;
            let n = 22;
            for i in 0..n {
                let turn = (i as f32 + t * 0.55) / n as f32 * TAU;
                let w = TAU / n as f32 * 0.25;
                let at = |a: f32, r: f32| mid + (side * a.cos() + up * a.sin()) * r;
                for (from, to, b) in [(600.0, 2600.0, 0.42), (2600.0, 5200.0, 0.26), (5200.0, 8500.0, 0.12)] {
                    pen.plain(
                        [at(turn - w, to), at(turn + w, to), at(turn - w, from), at(turn + w, from)],
                        colour(rainbow(i as f32 / n as f32 * 2.0) * 1.15, a * b),
                    );
                }
            }
            let bow = ease(t / 1.3);
            let steps = 36;
            for i in 0..7 {
                let r = 3300.0 - i as f32 * 130.0;
                for j in 0..(steps as f32 * bow) as u32 {
                    let at = |j: u32, r: f32| {
                        let a = PI - j as f32 / steps as f32 * PI;
                        mid - way * 100.0 + side * a.cos() * r * 1.05 + up * a.sin() * r
                    };
                    pen.plain(
                        [at(j, r), at(j + 1, r), at(j, r - 132.0), at(j + 1, r - 132.0)],
                        colour(rainbow(i as f32 * 0.125) * 1.15, a * 0.8),
                    );
                }
            }
            for i in 0..some(60) {
                let q = p.seed.wrapping_add(i * 5);
                let at = mid + side * both(q, 1) * 6000.0 + up * (500.0 + 4200.0 * unit(q, 2));
                let blink = 0.55 + 0.45 * (t * (1.5 + 2.0 * unit(q, 3)) + i as f32).sin();
                pen.card(
                    at,
                    Vec2::splat(130.0 + 110.0 * unit(q, 4)),
                    i as f32,
                    if i % 3 == 0 { STAR } else { SPARK },
                    false,
                    colour(GOLD.lerp(Vec3::ONE, 0.5) * 1.4, a * blink),
                );
            }
        }
        Act::Shells(n) => {
            for i in 0..n {
                let q = p.seed.wrapping_add(i as u32 * 101);
                let t = t - i as f32 * 0.34;
                let (rise, open) = (0.45, 1.5);
                if !(0.0..rise + open).contains(&t) {
                    continue;
                }
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let top = p.at + l.right * size * side * (1.6 + 2.4 * unit(q, 1)) + up * size * (3.0 + 2.4 * unit(q, 2));
                let c = rainbow(unit(q, 3));
                if t < rise {
                    let at = p.at.lerp(top, out(t / rise));
                    pen.card(at, Vec2::splat(0.2 * size), t * 9.0, SPARK, false, colour(GOLD * 1.8, a));
                    continue;
                }
                let u = (t - rise) / open;
                let (r, n) = (size * 1.5 * out(u * 1.5), some(44));
                for j in 0..n {
                    let v = form(i as u32 + p.seed, j as f32 / n as f32);
                    let at = top + (l.right * v.x + l.up * v.y) * r - up * u * u * size * 0.9;
                    let ink = if j % 3 == 0 { Vec3::ONE } else { c } * 1.5;
                    pen.card(
                        at,
                        Vec2::splat(0.15 * size * (1.0 - u * 0.6)),
                        u * 5.0,
                        if j % 2 == 0 { SPARK } else { STAR },
                        false,
                        colour(ink, a * ease((1.0 - u) / 0.5)),
                    );
                }
            }
        }
        Act::Bolts => {
            // Behind the ball, by turns to its left and right: it stays in sight.
            // A golfer who stands beside it hides them, not the other way round.
            let back = (p.at - l.eye).with_y(0.0).normalize_or_zero() * (1.1 * size + 1.5);
            for i in 0..4u32 {
                let q = t - i as f32 * 0.42;
                if !(0.0..0.5).contains(&q) {
                    continue;
                }
                let n = 11;
                let seed = p.seed.wrapping_add(i * 9 + (q * 12.0) as u32 * 1009);
                let foot = p.at + back + l.right * if i % 2 == 0 { 1.1 } else { -1.1 } * size;
                let foot = foot.with_y((l.ground)(foot.x, foot.z));
                let lean = l.right * both(seed, 90) * 2.0 * size;
                let knot = |j: u32| {
                    let u = j as f32 / n as f32;
                    let jag = (1.0 - u) * size * 0.9 * ((j > 0) as u32 as f32);
                    foot + (up * 11.0 * size + lean) * (1.0 - u) + l.right * both(seed, j) * jag
                };
                let a = a * ease((0.5 - q) / 0.4);
                let wide = |j: u32| size * (0.09 - 0.05 * j as f32 / n as f32);
                pen.spot(foot, size * 1.1, colour(Vec3::new(0.6, 0.8, 1.0) * 1.4, a * 0.7));
                pen.bolt(&(0..=n).map(|j| (knot(j), wide(j), a)).collect::<Vec<_>>());
                // Two arms leap off.
                for j in [3, 6] {
                    let (from, arm) = (knot(j), l.right * both(seed, j + 40).signum() * size);
                    let ends = [
                        from,
                        from + arm * 0.7 - up * size * 0.5,
                        from + arm * 0.9 - up * size * 1.2,
                        from + arm * 1.7 - up * size * 1.7,
                    ];
                    pen.bolt(&ends.map(|p| (p, wide(j) * 0.55, a * 0.8)));
                }
            }
        }
        Act::Twister(mix, n) => {
            let n = some(n);
            for i in 0..n {
                let q = p.seed.wrapping_add(i * 11);
                let u = (i as f32 / n as f32 + t * 0.34).fract();
                let turn = i as f32 * 2.4 + t * (6.5 - 2.5 * u);
                let r = size * (0.35 + 1.5 * u) * ease(k * 5.0);
                let at = p.at + Vec3::new(turn.cos() * r, u * 4.2 * size, turn.sin() * r);
                let (c, ink, big) = mix.bit(i, p.tint);
                pen.card(
                    at,
                    Vec2::splat(0.14 * size * big * (0.8 + 0.5 * unit(q, 1))),
                    turn * 0.7,
                    c,
                    i % 2 == 0,
                    colour(ink, a * stay(u, 0.08, 0.25) * stay(k, 0.1, 0.25)),
                );
            }
        }
        Act::Disco => {
            let come = bounce(k * 3.2);
            let show = stay(k, 0.05, 0.15);
            let at = p.at + up * size * (3.1 + 6.0 * come);
            for i in 0..some(26) {
                let q = p.seed.wrapping_add(i * 3);
                let (turn, r) = (unit(q, 1) * TAU + t * 0.9, size * (0.5 + 4.2 * unit(q, 2)));
                let on = p.at + Vec3::new(turn.cos() * r, 0.0, turn.sin() * r);
                pen.spot(on, size * 0.42, colour(rainbow(i as f32 * 0.21 + t * 0.15) * 1.4, a * show * 0.75 * (1.0 - come)));
            }
            for i in 0..7 {
                let turn = (i as f32 / 7.0 + 0.5) * TAU + t * 0.9;
                let end = p.at + Vec3::new(turn.cos(), 0.0, turn.sin()) * size * 3.4;
                let side = (end - at).cross(l.eye - at).normalize_or(Vec3::X) * size;
                pen.soft(
                    [at - side * 0.08, at + side * 0.08, end - side * 0.5, end + side * 0.5],
                    colour(rainbow(i as f32 / 7.0 + t * 0.15) * 1.3, a * show * 0.34 * (1.0 - come)),
                );
            }
            pen.plain(
                [
                    at + up * size * 14.0 - l.right * 0.015 * size,
                    at + up * size * 14.0 + l.right * 0.015 * size,
                    at - l.right * 0.015 * size,
                    at + l.right * 0.015 * size,
                ],
                colour(Vec3::splat(0.25), a * show),
            );
            pen.card(
                at,
                Vec2::splat(0.95 * size),
                (t * 2.0).sin() * 0.05,
                MIRROR,
                (t * 5.0) as u32 % 2 == 1,
                colour(Vec3::ONE, a * show),
            );
            for i in 0..5 {
                let v = Vec2::from_angle(i as f32 * 2.4 + (t * 1.5).floor() * 1.3) * size * 0.6;
                let q = (t * 1.5 + i as f32 * 0.2).fract();
                pen.card(
                    at + l.right * v.x + l.up * v.y,
                    Vec2::splat(0.5 * size * (q * PI).sin()),
                    0.4,
                    SPARK,
                    false,
                    colour(Vec3::ONE * 1.8, a * show),
                );
            }
        }
        Act::Crown => {
            let drop = bounce(t / 0.9);
            let at = p.at + up * (size * (0.50 + 5.0 * drop) + 0.05);
            let big = size * 0.52 * stay(k, 0.03, 0.15);
            pen.card(at, Vec2::splat(big), (t * 3.0).sin() * 0.12, CROWN, false, colour(Vec3::ONE, a));
            for i in 0..6 {
                let u = (t * 0.9 + i as f32 / 6.0).fract();
                let turn = i as f32 * TAU / 6.0 + t;
                let to = at + l.right * turn.cos() * big * 1.6 + l.up * turn.sin() * big * 1.2;
                pen.card(
                    to,
                    Vec2::splat(0.2 * size * (u * PI).sin()),
                    0.0,
                    SPARK,
                    false,
                    colour(GOLD * 1.7, a * ease((t - 0.45) / 0.2)),
                );
            }
        }
        Act::Rain(mix, n) => {
            let side = p.dir;
            let deep = (p.at - l.eye).with_y(0.0).normalize_or(Vec3::Z);
            for i in 0..some(n) {
                let q = p.seed.wrapping_add(i * 23);
                let (top, pace) = (size * 6.5, size * (2.6 + 1.6 * unit(q, 1)));
                // The first ones have a way to go, and each comes again until it is over.
                let down = t * pace - unit(q, 2) * top * 0.8;
                if down < 0.0 {
                    continue;
                }
                let u = (down / top).fract();
                let swing = (t * 2.2 + i as f32).sin() * size * 0.25;
                let at = p.at + side * (both(q, 3) * 6.5 * size + swing) + deep * unit(q, 4) * 5.0 * size + up * (1.0 - u) * top;
                let (c, ink, big) = mix.bit(q, p.tint);
                let roll = both(q, 5) * (0.5 + t * 2.5);
                pen.card(
                    at,
                    Vec2::splat(0.15 * size * big),
                    roll,
                    c,
                    unit(q, 6) < 0.5,
                    colour(ink, a * stay(u, 0.08, 0.1) * stay(k, 0.05, 0.2)),
                );
            }
        }
        Act::Path => {
            let long: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
            if long < 0.5 {
                return;
            }
            let step = (long / 46.0).max(0.16);
            let (mut gone, mut next, mut i) = (0.0, 0.0, 0);
            // It runs after the ball and into the hole.
            let head = if l.calm { long } else { long * ease(t / 0.8) };
            let a = a * ease((1.0 - k) / 0.35);
            for w in path.windows(2) {
                let d = w[0].distance(w[1]);
                let side = (w[1] - w[0]).cross(up).normalize_or(Vec3::X);
                while next <= gone + d && next <= head {
                    let at = w[0].lerp(w[1], ((next - gone) / d.max(1e-4)).clamp(0.0, 1.0));
                    let wave = 0.5 + 0.5 * (next * 1.6 - t * 9.0).sin();
                    let c = rainbow(next * 0.11 - t * 0.5) * (1.1 + 0.9 * wave);
                    pen.spot(at, step * 1.15, colour(c, a * (0.45 + 0.35 * wave)));
                    if p.size > 1.0 {
                        for k in [-1.0, 1.0] {
                            let lamp = pen.ground(at.x + side.x * 0.34 * k, at.z + side.z * 0.34 * k) + up * (0.07 + 0.16 * wave);
                            pen.card(
                                lamp,
                                Vec2::splat(0.10),
                                0.0,
                                if i % 2 == 0 { STAR } else { HEART },
                                false,
                                colour(rainbow(i as f32 * 0.07 + 0.3 * k), a),
                            );
                        }
                    }
                    (next, i) = (next + step, i + 1);
                }
                gone += d;
            }
        }
    }
}

/// The edge of what a shell draws in the sky.
fn form(n: u32, u: f32) -> Vec2 {
    let a = u * TAU;
    match n % 4 {
        0 => {
            let (s, c) = a.sin_cos();
            Vec2::new(s.powi(3), (13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) / 16.0)
        }
        1 => {
            let q = (u * 5.0).fract() * 2.0;
            let r = 1.0 - 0.55 * (1.0 - (q - 1.0).abs());
            Vec2::from_angle(a + PI / 2.0) * r
        }
        // A face that laughs.
        2 => match u {
            u if u < 0.6 => Vec2::from_angle(u / 0.6 * TAU),
            u if u < 0.84 => Vec2::from_angle(PI + (u - 0.6) / 0.24 * PI) * 0.6,
            u => {
                let side = if u < 0.92 { -0.35 } else { 0.35 };
                Vec2::new(side, 0.32) + Vec2::from_angle(u * 50.0 * TAU) * 0.08
            }
        },
        _ => Vec2::from_angle(a * 2.0) * if u < 0.5 { 1.0 } else { 0.55 },
    }
}

/// What a ball pulls behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trail {
    Dust,
    Rings,
    Notes,
    Rainbow,
    Comet,
    Lightning,
}

impl Trail {
    pub fn of(step: Step, n: usize) -> Self {
        match step {
            Step::Good => [Trail::Dust, Trail::Rings, Trail::Notes][n % 3],
            _ => [Trail::Rainbow, Trail::Comet, Trail::Lightning][n % 3],
        }
    }
}

/// What the ball in the air pulls behind it.
#[derive(Clone, Copy)]
pub struct Tail {
    pub kind: Trail,
    /// Hoops as well, after a perfect strike.
    pub hoops: bool,
    /// How hot their row of good shots burns.
    pub heat: f32,
    pub tint: Vec3,
    pub seed: u32,
}

/// A ball in the air: where it was and when, the last place being where it is.
pub struct Way<'a> {
    pub pts: &'a [Vec3],
    pub times: &'a [f32],
    /// Seconds since it came down.
    pub down: f32,
}

impl Way<'_> {
    fn at(&self, t: f32) -> Vec3 {
        let i = self.times.partition_point(|x| *x <= t).clamp(1, self.times.len() - 1);
        let (a, b) = (self.times[i - 1], self.times[i]);
        self.pts[i - 1].lerp(self.pts[i], ((t - a) / (b - a).max(1e-4)).clamp(0.0, 1.0))
    }
}

pub fn trail(w: &Way, tail: &Tail, l: &Look, s: &mut Strip) {
    let Tail { kind, hoops, heat, tint, seed } = *tail;
    let n = w.pts.len();
    if n < 3 || w.times.len() != n {
        return;
    }
    let fade = (1.0 - w.down * 0.8).clamp(0.0, 1.0);
    if fade <= 0.0 {
        return;
    }
    let now = w.times[n - 1];
    let mut pen = Pen { s, l };
    // As wide as the ball needs it to be seen, whatever the distance.
    let wide = |p: Vec3| (p.distance(l.eye) * 0.0052).max(0.05);
    // Nothing large right before the lens.
    let far = w.pts[n - 1].distance(l.eye).max(1.0);
    let near = |p: Vec3| (p.distance(l.eye) / far.min(25.0) * 3.0 - 0.6).clamp(0.0, 1.0);
    let kind = if l.calm {
        if matches!(kind, Trail::Comet | Trail::Lightning | Trail::Rainbow) { Trail::Rainbow } else { Trail::Dust }
    } else {
        kind
    };
    // So many seconds of it are before the lens.
    let seen = 0.8 * far / (w.pts[n - 1].distance(w.at((now - 0.1).max(0.0))) * 10.0).max(1.0);
    // It winds round the way of the ball and opens like a horn: from behind, a plain trail is one thin line.
    let turn = if seed % 2 == 0 { 5.5 } else { -5.5 };
    let wind = |born: f32, arm: f32| {
        let p = w.at(born);
        let back = p.distance(w.pts[n - 1]) / far;
        let (s, c) = (seed as f32 + (born + back.min(1.5)) * turn + arm * TAU).sin_cos();
        (l.right * c + l.up * s) * wide(p) * if l.calm { 0.0 } else { 22.0 * ease(back * 1.3) }
    };
    match kind {
        Trail::Rainbow => {
            let jump = (n / if l.few < 0.5 { 40 } else { 90 }).max(1);
            let mut knots: Vec<usize> = (0..n).step_by(jump).collect();
            if knots.last() != Some(&(n - 1)) {
                knots.push(n - 1);
            }
            // Broad, and narrow at the ball.
            let rail = |i: usize| {
                let (p, q) = (w.pts[i], w.pts[(i + 1).min(n - 1)] - w.pts[i.saturating_sub(1)]);
                let p = p + wind(w.times[i], 0.0);
                let back = p.distance(w.pts[n - 1]) / far;
                (
                    p,
                    q.cross(l.eye - p).normalize_or(Vec3::X)
                        * wide(p)
                        * (0.6 + 3.0 * ease((now - w.times[i]) * 2.0) + 4.5 * ease(back * 1.3)),
                )
            };
            for v in knots.windows(2) {
                let ((p, x), (q, y)) = (rail(v[0]), rail(v[1]));
                let old = now - w.times[v[1]];
                let a = fade * near(p) * (0.25 + 0.6 * (1.0 - old / 5.0).max(0.0)) * ease(v[0] as f32 / n as f32 * 12.0);
                for b in 0..6 {
                    let [e, f] = [b, b + 1].map(|b| b as f32 / 3.0 - 1.0);
                    pen.plain([p + x * e, q + y * e, p + x * f, q + y * f], colour(rainbow(b as f32 / 7.0) * 1.3, a));
                }
            }
            if !l.calm {
                let gap = if l.few < 0.5 { 0.16 } else { 0.08 };
                let last = (now / gap) as u32;
                for i in last.saturating_sub((1.8 / gap) as u32)..last {
                    let (born, q) = (i as f32 * gap, seed.wrapping_add(i * 11));
                    let old = (now - born + w.down) / 1.8;
                    let p = w.at(born) + wind(born, 0.5);
                    let big = wide(p);
                    let off = l.right * both(q, 1) * big * (2.0 + 5.0 * old) + l.up * both(q, 2) * big * 1.5
                        - Vec3::Y * old * old * big * 9.0;
                    let a = near(p) * fade * (1.0 - old).max(0.0);
                    pen.card(
                        p + off,
                        Vec2::splat(big * 3.0 * (1.0 - old * 0.4)),
                        now * 5.0 * both(q, 3),
                        STAR,
                        false,
                        colour(rainbow(unit(q, 4)) * 1.2, a),
                    );
                }
            }
        }
        Trail::Comet => {}
        Trail::Lightning => {
            // One bolt, as jagged on the screen wherever it is seen from: a knot after every so many widths of the ball.
            let ahead = l.up.cross(l.right);
            let flat =
                |p: Vec3| Vec2::new((p - l.eye).dot(l.right), (p - l.eye).dot(l.up)) / (p - l.eye).dot(ahead).max(0.3) / 0.0052;
            let (steps, beat) = (80, (now * 9.0) as u32);
            let (mut knots, mut was, mut gone) = (vec![], flat(w.pts[n - 1]), 4.0);
            for i in 0..=steps {
                let p = w.at((now - i as f32 / steps as f32 * 3.0).max(0.0));
                let at = flat(p);
                gone += at.distance(was);
                was = at;
                if gone >= 6.5 && knots.len() < 15 {
                    gone = 0.0;
                    knots.push((p, at));
                }
            }
            let bolt: Vec<Vec3> = (0..knots.len())
                .map(|i| {
                    let way = (knots[(i + 1).min(knots.len() - 1)].1 - knots[i.saturating_sub(1)].1).normalize_or(Vec2::Y).perp();
                    let (p, side) = (knots[i].0, if i % 2 == 0 { 1.0 } else { -1.0 });
                    let jag = side * (2.0 + 0.45 * i as f32) * (0.75 + 0.5 * unit(seed.wrapping_add(beat * 131), i as u32));
                    p + (l.right * way.x + l.up * way.y) * wide(p) * if i == 0 { 0.0 } else { jag }
                })
                .collect();
            let old = |i: usize| fade * (1.0 - i as f32 / 16.0);
            pen.bolt(&bolt.iter().enumerate().map(|(i, p)| (*p, wide(*p) * 0.65, old(i) * near(*p))).collect::<Vec<_>>());
            for (i, v) in bolt.windows(2).enumerate() {
                let a = old(i) * near(v[1]);
                // Here and there a short one leaps off to the side.
                if (i as u32 + beat) % 4 == 2 {
                    let (p, big) = (v[1], wide(v[1]));
                    let off = (v[1] - v[0]).normalize_or(l.up);
                    let bend = p + off * big * 4.0 + l.up * big * 1.2;
                    let end = bend + off * big * 3.0 - l.up * big * 2.2;
                    pen.bolt(&[(p, big * 0.4, a * 0.9), (bend, big * 0.3, a * 0.8), (end, big * 0.2, a * 0.6)]);
                }
            }
            for (i, p) in bolt.iter().enumerate().skip(1) {
                pen.card(
                    *p,
                    Vec2::splat(wide(*p) * 2.6),
                    i as f32 + beat as f32,
                    SPARK,
                    false,
                    colour(Vec3::new(0.75, 0.9, 1.0) * 1.7, old(i) * near(*p)),
                );
            }
        }
        Trail::Dust | Trail::Notes => {
            let gap = if l.few < 0.5 { 0.09 } else { 0.045 };
            let last = (now / gap) as u32;
            for i in last.saturating_sub((2.6 / gap) as u32)..last {
                let (born, q) = (i as f32 * gap, seed.wrapping_add(i * 7));
                let old = (now - born + w.down) / 2.6;
                let p = w.at(born);
                let big = wide(p);
                let (c, ink, size) = if kind == Trail::Notes && i % 3 == 0 {
                    (NOTE, rainbow(i as f32 * 0.04), 2.9)
                } else {
                    (SPARK, GOLD.lerp(tint, unit(q, 5)) * 1.6, 1.3)
                };
                let swing = wind(born, if kind == Trail::Notes { (i % 2) as f32 * 0.5 } else { unit(q, 6) }) * 0.8;
                let off = (l.right * both(q, 1) + l.up * both(q, 2)) * big * (0.6 + 2.0 * old) - Vec3::Y * old * big * 2.5;
                let twinkle = 0.7 + 0.3 * (now * 14.0 + i as f32).sin();
                pen.card(
                    p + swing + off,
                    Vec2::splat(big * size * (1.0 - old * 0.5)),
                    both(q, 3) * 0.4,
                    c,
                    false,
                    colour(ink, near(p) * fade * (1.0 - old).max(0.0) * twinkle),
                );
            }
        }
        Trail::Rings => {}
    }
    if kind == Trail::Rings || hoops && !l.calm {
        let gap = if kind == Trail::Rings { 0.17 } else { 0.3 };
        for i in ((now - 2.6).max(0.0) / gap) as u32 + 1..(now / gap) as u32 {
            let born = i as f32 * gap;
            let old = (now - born + w.down) / 2.6;
            let p = w.at(born);
            let dir = (w.at(born + 0.05) - w.at(born - 0.05)).normalize_or(Vec3::Z);
            let (x, y) = dir.any_orthonormal_pair();
            let (r, big) =
                (wide(p) * (1.2 + if hoops { 20.0 } else { 11.0 } * out(old)), wide(p) * if hoops { 1.6 } else { 1.0 });
            let a = near(p) * fade * (1.0 - old).max(0.0) * 0.8;
            let c = rainbow(i as f32 * 0.07).lerp(Vec3::ONE, 0.35);
            let m = 18;
            let at = |j: u32, r: f32| p + (x * (j as f32 / m as f32 * TAU).cos() + y * (j as f32 / m as f32 * TAU).sin()) * r;
            for j in 0..m {
                pen.plain([at(j, r + big * 0.5), at(j + 1, r + big * 0.5), at(j, r), at(j + 1, r)], colour(c, a));
            }
        }
    }
    let heat = if kind == Trail::Comet { heat.max(0.5) } else { heat };
    // It goes out as soon as the ball is down, or it would be one blot there.
    let burns = (heat * 4.0).min(1.0) * (1.0 - w.down * 3.0).max(0.0);
    if burns > 0.0 && !l.calm {
        let n = (70.0 * l.few.max(0.4)) as u32;
        let long = (0.55 + 0.6 * heat).min(seen);
        for i in (0..n).rev() {
            let u = i as f32 / n as f32;
            let p = w.at((now - u * long).max(0.0));
            let q = seed.wrapping_add(i * 3 + (now * 24.0) as u32 * 53);
            let big = wide(p) * (1.0 + heat);
            let off = wind(now - u * long, (i % 2) as f32 * 0.5) * 0.9
                + (l.right * both(q, 1) + l.up * both(q, 2)) * big * (0.35 + 1.4 * u);
            let hot = Vec3::new(1.0, 0.92, 0.45).lerp(Vec3::new(1.0, 0.25, 0.04), (u * 1.6).min(1.0)) * 1.7;
            // The ball itself stays free.
            let a = burns * near(p) * (1.0 - u) * 0.8 * ease(u * 14.0);
            let (c, size) = if i % 5 == 0 { (FLAME, 4.0) } else { (DOT, 3.0) };
            pen.card(
                p + off,
                Vec2::splat(big * size * (1.0 - 0.6 * u)),
                both(q, 4) * 0.5,
                c,
                q % 2 == 0,
                colour(if c == FLAME { Vec3::ONE * 1.3 } else { hot }, a),
            );
        }
    }
}

/// Behind a ball that runs over the grass: colours where it was, and ducklings that want to have it. `pts` is its way since
/// it came down.
pub fn rolled(pts: &[Vec3], fade: f32, tail: &Tail, l: &Look, s: &mut Strip) {
    let long: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (Some(ball), true) = (pts.last(), fade > 0.0) else { return };
    let size = (ball.distance(l.eye) / 13.0).clamp(0.55, 7.0);
    // So many metres behind the ball, and the way it went there.
    let at = |mut d: f32| {
        for w in pts.windows(2).rev() {
            let one = w[0].distance(w[1]);
            if d <= one {
                return (w[1].lerp(w[0], d / one.max(1e-4)), w[1] - w[0]);
            }
            d -= one;
        }
        (pts[0], Vec3::Z)
    };
    let mut pen = Pen { s, l };
    let (gap, reach) = (0.2 * size, 7.0 * size);
    for i in 1..36 {
        let d = i as f32 * gap;
        if d > long.min(reach) {
            break;
        }
        pen.spot(at(d).0, 0.2 * size, colour(rainbow((long - d) / size * 0.13) * 1.3, fade * 0.75 * (1.0 - d / reach)));
    }
    if l.calm {
        return;
    }
    for i in 0..if tail.hoops { 5 } else { 2 } {
        let d = (0.75 + 0.62 * i as f32) * size;
        if d > long {
            break;
        }
        let (p, way) = at(d);
        // They hop as far as they get, and stand when it lies.
        let hop = (long / size * 3.5 + i as f32 * 1.1).sin().abs();
        let half = size * if i == 0 { 0.30 } else { 0.22 } * ease((long - d) / size * 2.0) * ease(fade * 2.0);
        let p = pen.ground(p.x, p.z) + Vec3::Y * (half * 0.9 + hop * 0.2 * size);
        pen.card(
            p,
            Vec2::new(half, half * (0.9 + 0.2 * hop)),
            (hop - 0.5) * 0.3,
            DUCK,
            way.dot(l.right) < 0.0,
            colour(Vec3::ONE, 1.0),
        );
    }
}

/// Small flames behind a ball that waits, while they are on fire.
pub fn embers(at: Vec3, heat: f32, t: f32, l: &Look, s: &mut Strip) {
    let mut pen = Pen { s, l };
    let back = (at - l.eye).with_y(0.0).normalize_or(Vec3::Z);
    let size = (at.distance(l.eye) / 9.0).clamp(0.5, 3.0) * (0.10 + 0.09 * heat);
    for i in 0..7 {
        let turn = (i as f32 / 6.0 - 0.5) * PI * 1.15;
        let way = back * turn.cos() + Vec3::Y.cross(back) * turn.sin();
        let lick = if l.calm { 1.0 } else { 0.82 + 0.28 * (t * 11.0 + i as f32 * 2.1).sin() };
        let p = pen.ground(at.x + way.x * size * 1.5, at.z + way.z * size * 1.5) + Vec3::Y * size * lick * 0.85;
        pen.card(p, Vec2::new(size * 0.8, size * lick), 0.0, FLAME, i % 2 == 0, colour(Vec3::ONE * 1.2, 0.85));
    }
}

/// The ball after it has come down, `t` seconds ago, never so small that it is lost in what flies about it. In the hole
/// it is gone.
pub fn mark(ball: Vec3, t: f32, fade: f32, l: &Look, s: &mut Strip) {
    if ball.y < (l.ground)(ball.x, ball.z) - 0.02 {
        return;
    }
    let bare = Look { ball: None, ..*l };
    let at = ball + Vec3::Y * BALL_SIZE;
    let least = (at - l.eye).dot(l.up.cross(l.right)).max(0.1) * l.half.y * (0.03 - 0.01 * ease((t - 0.5) / 0.7));
    // So near that it is seen as it is.
    let need = ease((least / BALL_SIZE - 1.0) / 0.5) * ease(t / 0.08) * fade;
    let half = Vec2::splat(least.max(BALL_SIZE));
    Pen { s, l: &bare }.card(at.lerp(l.eye, 0.04), half * 0.96, 0.0, BALL, false, colour(Vec3::ONE, need));
}

/// Where a show takes place.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub ball: Vec3,
    pub pin: Vec3,
    /// Level, where the shot went.
    pub ahead: Vec3,
    /// Level, to the right of the picture.
    pub across: Vec3,
    pub view: Vec3,
    pub tint: Vec3,
    pub seed: u32,
}

/// So many ways there are to show a strike, and a result.
pub const STRIKES: usize = 4;
pub const RESULTS: usize = 4;

/// `hot`: three good ones in a row were before it.
pub fn struck(step: Step, hot: bool, n: usize, w: &Place) -> Vec<Piece> {
    let piece = |act, life, size| Piece { act, at: w.ball, dir: w.ahead, wait: 0.0, life, size, seed: w.seed, tint: w.tint };
    match step {
        Step::Good => {
            let mix = [Mix::Stars, Mix::Hearts, Mix::Paper, Mix::Notes][n % STRIKES];
            let mut p = vec![piece(Act::Ring(1), 0.8, 0.9), piece(Act::Spray(mix, 14), 1.0, 0.9)];
            if hot {
                p.push(piece(Act::Spray(Mix::Flames, 18), 1.1, 1.1));
            }
            p
        }
        _ => {
            let mut p =
                vec![piece(Act::Ring(4), 1.5, 1.8), piece(Act::Rays, 0.7, 1.7), piece(Act::Spray(Mix::Sparks, 34), 0.9, 2.0)];
            match n % STRIKES {
                0 => p.extend([piece(Act::Spray(Mix::Stars, 50), 1.6, 1.6), piece(Act::Fountain(Mix::Stars, 50), 1.9, 1.1)]),
                1 => p.extend([piece(Act::Spray(Mix::Ducks, 34), 1.8, 1.6), piece(Act::Target, 1.2, 1.0)]),
                2 => p.extend([piece(Act::Bolts, 1.3, 0.9), piece(Act::Spray(Mix::All, 46), 1.6, 1.6)]),
                _ => p.extend([piece(Act::Spray(Mix::Flames, 30), 1.4, 1.5), piece(Act::Twister(Mix::Flames, 60), 1.6, 0.9)]),
            }
            if hot {
                p.extend([
                    piece(Act::Rays, 1.1, 3.0),
                    piece(Act::Spray(Mix::Flames, 50), 1.6, 2.4),
                    piece(Act::Twister(Mix::Flames, 110), 1.9, 1.5),
                    piece(Act::Shells(5), 2.6, 1.8),
                ]);
            }
            p
        }
    }
}

/// Where a good strike comes down on short grass, so many metres from the flag.
pub fn landed(step: Step, left: f32, w: &Place) -> Vec<Piece> {
    let piece = |act, life, size| Piece { act, at: w.ball, dir: w.across, wait: 0.0, life, size, seed: w.seed, tint: w.tint };
    if step == Step::Good {
        return vec![
            piece(Act::Ring(1), 0.9, 1.2),
            piece(Act::Spray(Mix::Stars, 16), 1.1, 1.0),
            piece(Act::Spray(Mix::Ducks, 3), 1.3, 0.9),
        ];
    }
    let mut p = vec![piece(Act::Ring(4), 1.5, 2.0), piece(Act::Rays, 0.7, 1.6), piece(Act::Spray(Mix::Stars, 44), 1.5, 1.7)];
    p.extend(match w.seed % 3 {
        0 => [piece(Act::Shells(3), 2.6, 0.9), piece(Act::Target, 1.4, 1.0)],
        1 => [piece(Act::Fountain(Mix::Hearts, 50), 2.2, 1.1), piece(Act::Spray(Mix::Ducks, 20), 1.6, 1.4)],
        _ => [piece(Act::Bolts, 1.3, 0.9), piece(Act::Spray(Mix::Paper, 50), 1.6, 1.6)],
    });
    // The nearer, the louder.
    if left < 14.0 {
        p.extend([piece(Act::Spray(Mix::All, 40), 1.7, 2.2), piece(Act::Twister(Mix::Stars, 60), 1.9, 1.1)]);
    }
    if left < 5.0 {
        p.extend([piece(Act::Bolts, 1.8, 1.4), piece(Act::Rays, 1.2, 3.0), piece(Act::Shells(6), 2.9, 1.5)]);
    }
    p
}

/// Against the flagstick.
pub fn clanged(w: &Place) -> Vec<Piece> {
    let piece = |act, life, size| Piece { act, at: w.ball, dir: w.across, wait: 0.0, life, size, seed: w.seed, tint: w.tint };
    vec![piece(Act::Ring(2), 0.9, 1.0), piece(Act::Spray(Mix::Sparks, 24), 0.9, 1.2)]
}

/// How long it lasts.
pub fn length(v: &Verdict) -> f32 {
    match v.bird {
        Some(Bird::HoleInOne) => 9.0,
        Some(Bird::Albatross) => 7.0,
        _ => [1.7, 2.6, 4.0, 5.6][v.step as usize],
    }
}

pub fn result(v: &Verdict, n: usize, w: &Place) -> Vec<Piece> {
    let holed = matches!(v.feat, Feat::Putt | Feat::HoledOut) || v.bird.is_some();
    let at = if holed { w.pin } else { w.ball };
    let (long, n) = (length(v), n % RESULTS);
    let piece = |act, wait: f32, life: f32, size| Piece {
        act,
        at,
        dir: w.across,
        wait,
        life,
        size,
        seed: w.seed ^ (wait * 64.0) as u32,
        tint: w.tint,
    };
    let level = v.step.level();
    let mut p = Vec::new();
    if v.feat == Feat::Putt {
        p.push(piece(Act::Path, 0.0, long, if level > 1 { 1.5 } else { 1.0 }));
    }
    p.push(piece(Act::Ring(level), 0.0, 0.9 + 0.35 * level as f32, 0.8 + 0.35 * level as f32));
    let few = [Mix::Stars, Mix::Hearts, Mix::Notes, Mix::Balls][n];
    match v.step {
        Step::Good if holed => p.push(piece(Act::Fountain(few, 22), 0.0, long, 0.55)),
        Step::Good => match n {
            0 => p.push(piece(Act::Crown, 0.0, long, 1.0)),
            1 => p.push(piece(Act::Target, 0.0, long, 0.7)),
            2 => p.push(piece(Act::Parade(DUCK, 3), 0.0, long, 0.7)),
            _ => p.push(piece(Act::Spray(Mix::Stars, 16), 0.0, 1.2, 0.9)),
        },
        Step::Pure => {
            if holed {
                p.push(piece(Act::Fountain([Mix::Stars, Mix::Ducks, Mix::Paper, Mix::Hearts][n], 60), 0.0, long, 1.0));
            } else {
                p.push(piece(Act::Spray(few, 24), 0.0, 1.4, 1.2));
            }
            match n {
                0 => p.extend([piece(Act::Target, 0.0, long, 1.0), piece(Act::Crown, 0.3, long - 0.3, 1.4)]),
                1 => p.extend([piece(Act::Target, 0.0, long, 1.0), piece(Act::Twister(Mix::Stars, 36), 0.0, long, 1.0)]),
                2 => p.push(piece(Act::Parade(DUCK, 7), 0.0, long, 1.0)),
                _ => p.push(piece(Act::Shells(3), 0.0, long, 1.0)),
            }
        }
        Step::Superb => {
            p.extend([
                piece(Act::Beam, 0.0, long * 0.8, 1.2),
                piece(Act::Rays, 0.0, 1.1, 2.0),
                piece(Act::Spray(Mix::All, 50), 0.0, 1.7, 1.7),
            ]);
            if holed {
                p.push(piece(Act::Fountain([Mix::Ducks, Mix::All, Mix::Stars, Mix::Notes][n], 110), 0.0, long, 1.6));
            }
            match n {
                0 => p.extend([piece(Act::Saucer, 0.2, long - 0.2, 1.3), piece(Act::Target, 0.0, long, 1.3)]),
                1 => p.extend([
                    piece(Act::Disco, 0.0, long, 1.2),
                    piece(Act::Twister(Mix::Notes, 120), 0.1, long - 0.1, 1.3),
                    piece(Act::Parade(DUCK, 6), 0.3, long - 0.3, 1.0),
                ]),
                2 => p.extend([piece(Act::Bolts, 0.0, 1.9, 1.3), piece(Act::Twister(Mix::Flames, 80), 0.1, long - 0.1, 1.3)]),
                _ => p.extend([piece(Act::Parade(PIG, 6), 0.1, long - 0.1, 1.4), piece(Act::Shells(6), 0.2, long - 0.2, 1.3)]),
            }
        }
        Step::Unbelievable => {
            p.extend([
                piece(Act::Beam, 0.0, long, 2.0),
                piece(Act::Rays, 0.0, 1.6, 3.2),
                piece(Act::Bolts, 0.0, 1.9, 1.6),
                piece(Act::Spray(Mix::All, 90), 0.0, 2.2, 2.3),
                piece(Act::Shells(11), 0.5, long - 0.5, 1.7),
                piece(Act::Fountain([Mix::All, Mix::Ducks][n % 2], 170), 0.2, long - 0.2, 2.2),
            ]);
            match n {
                0 => p.extend([piece(Act::Disco, 0.2, long - 0.2, 1.7), piece(Act::Parade(PIG, 9), 0.3, long - 0.3, 1.8)]),
                1 => p.extend([
                    piece(Act::Saucer, 0.2, long - 0.2, 1.9),
                    piece(Act::Twister(Mix::Ducks, 60), 0.3, long - 0.3, 1.6),
                ]),
                2 => p.extend([
                    piece(Act::Twister(Mix::All, 130), 0.1, long - 0.1, 2.0),
                    piece(Act::Parade(DUCK, 14), 0.2, long - 0.2, 1.7),
                ]),
                _ => p.extend([
                    piece(Act::Saucer, 0.2, long - 0.2, 1.9),
                    piece(Act::Disco, 0.9, long - 0.9, 1.5),
                    piece(Act::Parade(DUCK, 10), 0.4, long - 0.4, 1.6),
                ]),
            }
        }
    }
    match v.bird {
        None => {}
        Some(Bird::Birdie) => p.push(piece(Act::Flock(7 + 2 * level), 0.1, long.max(3.2), 1.1)),
        Some(b @ Bird::Eagle) => p.push(piece(Act::Soar(b), 0.2, long - 0.2, 1.0)),
        Some(b @ Bird::Albatross) => p.extend([piece(Act::Soar(b), 0.3, 5.2, 1.0), piece(Act::Flock(6), 0.1, 5.0, 1.1)]),
        Some(Bird::HoleInOne) => {
            let sky = Piece { dir: w.view, ..piece(Act::Heaven, 0.0, long, 1.0) };
            // Under all the others.
            p.insert(0, sky);
            p.extend([piece(Act::Pigs(18), 0.4, long - 0.4, 1.5), piece(Act::Shells(20), 1.0, long - 1.0, 1.9)]);
        }
    }
    p
}

/// What goes on around the golfer once the camera has turned to them. `w.ball` is where they stand. Everything flies
/// behind them or low around their feet, so their face stays free.
pub fn encore(v: &Verdict, n: usize, w: &Place, ground: &dyn Fn(f32, f32) -> f32) -> Vec<Piece> {
    let n = n % RESULTS;
    let long = [0.0, 1.8, 3.4, 5.0][v.step as usize];
    // Metres behind them, and to the right.
    let piece = |act, (back, right, high): (f32, f32, f32), wait: f32, life: f32, size| {
        let p = w.ball + w.view * back + w.across * right;
        let at = Vec3::new(p.x, ground(p.x, p.z) + high, p.z);
        Piece {
            act,
            at,
            dir: w.across,
            wait,
            life,
            size,
            seed: w.seed ^ (wait * 64.0 + back * 9.0) as u32 ^ 0xE4C0,
            tint: w.tint,
        }
    };
    let (feet, ring) = ((0.0, 0.0, 0.0), (0.5, 0.0, 0.0));
    let mut p = Vec::new();
    match v.step {
        Step::Good => {}
        Step::Pure => {
            let mix = [Mix::Stars, Mix::Ducks, Mix::Notes, Mix::Hearts][n];
            p.extend([piece(Act::Ring(2), feet, 0.0, 1.2, 1.5), piece(Act::Spring(mix, 34), (1.3, 0.0, 0.0), 0.0, long, 1.7)]);
        }
        Step::Superb => {
            p.extend([
                piece(Act::Ring(3), feet, 0.0, 1.4, 1.9),
                piece(Act::Rays, (2.0, 0.0, 1.3), 0.0, 1.8, 3.4),
                piece(
                    Act::Spring([Mix::Stars, Mix::Notes, Mix::Flames, Mix::Hearts][n], 70),
                    (1.3, 0.0, 0.0),
                    0.1,
                    long - 0.1,
                    2.2,
                ),
            ]);
            match n {
                0 => p.extend([
                    piece(Act::Saucer, (7.0, 3.0, 0.0), 0.0, long, 1.15),
                    piece(Act::Parade(DUCK, 7), ring, 0.2, long - 0.2, 1.3),
                ]),
                1 => p.extend([
                    piece(Act::Disco, (7.0, -2.0, 0.0), 0.0, long, 1.0),
                    piece(Act::Parade(DUCK, 9), ring, 0.1, long - 0.1, 1.3),
                ]),
                2 => p.extend([
                    piece(Act::Twister(Mix::Flames, 90), (5.0, -2.2, 0.0), 0.0, long, 1.3),
                    piece(Act::Bolts, (8.0, 2.2, 0.0), 0.3, 1.9, 0.7),
                    piece(Act::Parade(PIG, 5), ring, 0.2, long - 0.2, 1.3),
                ]),
                _ => p.extend([
                    piece(Act::Pigs(7), (8.0, 0.0, 0.0), 0.0, long, 0.8),
                    piece(Act::Parade(PIG, 8), ring, 0.1, long - 0.1, 1.3),
                ]),
            }
        }
        Step::Unbelievable => {
            p.extend([
                piece(Act::Ring(4), feet, 0.0, 1.9, 2.4),
                piece(Act::Rays, (2.2, 0.0, 1.3), 0.0, 2.8, 5.5),
                piece(Act::Shells(11), (11.0, 0.0, 0.0), 0.2, long - 0.2, 0.8),
                piece(Act::Spring(Mix::All, 120), (1.4, 0.0, 0.0), 0.0, long, 2.6),
            ]);
            let (saucer, disco) = (
                piece(Act::Saucer, (7.0, 3.2, 0.0), 0.1, long - 0.1, 1.4),
                piece(Act::Disco, (7.5, if n == 0 { 2.4 } else { -2.4 }, 0.0), 0.3, long - 0.3, 1.1),
            );
            match n {
                0 => p.extend([
                    disco,
                    piece(Act::Pigs(12), (9.0, 0.0, 0.0), 0.0, long, 0.9),
                    piece(Act::Parade(PIG, 9), ring, 0.1, long - 0.1, 1.3),
                ]),
                1 => p.extend([
                    saucer,
                    piece(Act::Rain(Mix::Ducks, 90), (2.5, 0.0, 0.0), 0.0, long, 1.5),
                    piece(Act::Parade(DUCK, 12), ring, 0.1, long - 0.1, 1.3),
                ]),
                2 => p.extend([
                    piece(Act::Twister(Mix::All, 150), (5.5, -2.6, 0.0), 0.0, long, 1.6),
                    piece(Act::Rain(Mix::Balls, 110), (2.5, 0.0, 0.0), 0.2, long - 0.2, 1.4),
                    piece(Act::Parade(DUCK, 12), ring, 0.1, long - 0.1, 1.3),
                ]),
                _ => p.extend([
                    saucer,
                    disco,
                    piece(Act::Rain(Mix::All, 110), (2.5, 0.0, 0.0), 0.2, long - 0.2, 1.4),
                    piece(Act::Parade(PIG, 10), ring, 0.1, long - 0.1, 1.3),
                ]),
            }
        }
    }
    match v.bird {
        None => {}
        Some(Bird::Birdie) => p.push(piece(Act::Flock(9 + 2 * v.step.level()), (2.6, 0.0, 0.5), 0.0, long.max(2.6), 1.7)),
        Some(b @ Bird::Eagle) => p.push(piece(Act::Soar(b), (7.0, 0.0, 0.0), 0.0, 3.4, 1.0)),
        Some(b @ Bird::Albatross) => {
            p.extend([piece(Act::Soar(b), (12.0, 0.0, 0.0), 0.0, 4.6, 1.0), piece(Act::Flock(6), (2.6, 0.0, 0.5), 0.1, 4.6, 1.3)])
        }
        Some(Bird::HoleInOne) => {
            let sky = Piece { dir: w.view, ..piece(Act::Heaven, feet, 0.0, 7.5, 1.0) };
            p.insert(0, sky);
            p.extend([
                piece(Act::Pigs(18), (8.0, 0.0, 0.0), 0.2, 7.3, 0.9),
                piece(Act::Rain(Mix::All, 120), (3.0, 0.0, 0.0), 0.5, 7.0, 1.5),
            ]);
        }
    }
    p
}

/// The same for whoever wants less of it: no more than the second step, and fewer bits.
pub fn modest(v: Verdict) -> Option<Verdict> {
    let step = match v.step {
        Step::Good => return None,
        Step::Pure => Step::Good,
        _ => Step::Pure,
    };
    Some(Verdict { step, ..v })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place {
            ball: Vec3::new(3.0, 0.0, 2.0),
            pin: Vec3::ZERO,
            ahead: Vec3::Z,
            across: Vec3::X,
            view: Vec3::NEG_Z,
            tint: Vec3::ONE,
            seed: 5,
        }
    }
    fn look(calm: bool) -> Look<'static> {
        Look {
            eye: Vec3::new(0.0, 2.0, 9.0),
            right: Vec3::X,
            up: Vec3::Y,
            half: Vec2::new(0.74, 0.42),
            few: 1.0,
            calm,
            ball: None,
            ground: &|_, _| 0.0,
        }
    }
    fn drawn(p: &[Piece], t: f32, calm: bool) -> Vec<[f32; 3]> {
        let mut s = Strip::default();
        for q in p {
            draw(q, t, 0.0, &[Vec3::Z * 12.0, Vec3::Z * 6.0, Vec3::ZERO], &look(calm), &mut s);
        }
        s.places().to_vec()
    }
    fn all() -> Vec<Verdict> {
        let mut v = Vec::new();
        for step in Step::ALL {
            for feat in [Feat::Struck, Feat::Long, Feat::Near, Feat::Lagged, Feat::Putt, Feat::HoledOut] {
                v.push(Verdict { step, feat, bird: None });
            }
        }
        v.extend([Bird::Birdie, Bird::Eagle, Bird::Albatross, Bird::HoleInOne].map(|b| {
            let step = [Step::Pure, Step::Superb, Step::Unbelievable, Step::Unbelievable][b as usize];
            Verdict { step, feat: Feat::Putt, bird: Some(b) }
        }));
        v
    }

    #[test]
    fn every_show_draws_and_ends() {
        for v in all() {
            for n in 0..RESULTS {
                let p = result(&v, n, &place());
                let end = p.iter().map(|p| p.wait + p.life).fold(0.0, f32::max);
                assert!(end <= 9.1, "{v:?} {n} lasts {end}");
                for i in 0..40 {
                    let d = drawn(&p, end * i as f32 / 40.0 + 0.02, false);
                    assert!(d.iter().flatten().all(|x| x.is_finite()), "{v:?} {n}");
                }
                assert!(!drawn(&p, 0.3, false).is_empty() && !drawn(&p, 0.6, true).is_empty());
                assert!(drawn(&p, end + 0.1, false).is_empty());
            }
        }
    }

    #[test]
    fn the_golfer_has_a_share_and_keeps_the_face() {
        let (eye, flat) = (Vec3::new(0.0, 1.35, 4.0), |_: f32, _: f32| 0.0);
        let at = Place { ball: Vec3::ZERO, ..place() };
        let mut many = vec![];
        for v in all() {
            for n in 0..RESULTS {
                let p = encore(&v, n, &at, &flat);
                assert_eq!(p.is_empty(), v.step == Step::Good);
                let mut total = 0;
                for i in 1..60 {
                    let mut s = Strip::default();
                    let look = Look { eye, ..look(false) };
                    p.iter().for_each(|q| draw(q, i as f32 * 0.13, 0.0, &[], &look, &mut s));
                    total += s.places().len();
                    for q in s.places() {
                        // Between the lens and the golfer nothing comes as high as the chin.
                        let high = eye.y + (1.5 - eye.y) * (eye.z - q[2]) / eye.z;
                        assert!(q[2] < 0.25 || q[2] > eye.z || q[1] < high, "{v:?} {n}: {q:?}");
                    }
                }
                if v.feat == Feat::Putt && v.bird.is_none() {
                    many.push(total);
                }
            }
        }
        assert!(many.chunks(RESULTS).collect::<Vec<_>>().windows(2).all(|w| w[1].iter().min() > w[0].iter().max()), "{many:?}");
    }

    #[test]
    fn nothing_hides_the_ball() {
        let ball = Vec3::new(0.3, 1.4, 1.0);
        let look = Look { ball: Some(ball), ..look(false) };
        assert_eq!(look.clear(ball.lerp(look.eye, 0.3), 0.3), 0.0);
        assert_eq!(look.clear(ball + (ball - look.eye).normalize(), 0.3), 0.0);
        assert_eq!(look.clear(ball + (ball - look.eye).normalize() * 4.0, 0.3), 1.0);
        assert_eq!(look.clear(ball.lerp(look.eye, 0.3) + Vec3::X, 0.3), 1.0);
    }

    #[test]
    fn a_ball_far_away_is_marked_and_a_near_one_is_not() {
        let marked = |far: f32, y: f32| {
            let (look, mut s) = (look(false), Strip::default());
            mark((look.eye - Vec3::Z * far).with_y(y), 0.5, 1.0, &look, &mut s);
            s.places().len()
        };
        assert!(marked(30.0, 0.0) > 0);
        assert_eq!(marked(1.0, 0.0), 0);
        // In the hole.
        assert_eq!(marked(30.0, -0.1), 0);
    }

    #[test]
    fn more_with_every_step() {
        for feat in [Feat::Near, Feat::Putt] {
            for n in 0..RESULTS {
                // All there is to see from beginning to end.
                let many = Step::ALL.map(|step| {
                    let p = result(&Verdict { step, feat, bird: None }, n, &place());
                    (1..40).map(|i| drawn(&p, i as f32 * 0.2, false).len()).sum::<usize>()
                });
                assert!(many.windows(2).all(|w| w[1] as f32 > w[0] as f32 * 1.2), "{feat:?} {n} {many:?}");
            }
        }
    }

    #[test]
    fn with_less_motion_nothing_moves() {
        for v in all() {
            for n in 0..RESULTS {
                let p = result(&v, n, &place());
                let mut one = p.clone();
                for q in &mut one {
                    q.wait = 0.0;
                    q.life = 3.0;
                }
                assert_eq!(drawn(&one, 1.2, true), drawn(&one, 1.6, true), "{v:?} {n}");
            }
        }
    }
}
