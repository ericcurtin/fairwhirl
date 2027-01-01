// SPDX-License-Identifier: Apache-2.0
//! Icons, medals, rings and hole plans, made of shapes. `cargo xtask phone` uses this file, too.

use fairwhirl_content::{
    course::Course,
    terrain::{Land, Spot},
};
use fairwhirl_core::progress::Metric;
use glam::{DVec2, Quat, Vec2, Vec3};
use std::collections::VecDeque;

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
        self.part([v(-9.0, -9.0), v(9.0, 9.0)], d, ink);
    }
    /// The same for a shape that lies between two corners.
    fn part(&mut self, [low, high]: [Vec2; 2], d: impl Fn(Vec2) -> f32, ink: impl Fn(Vec2) -> Ink) {
        let half = self.w.min(self.h) as f32 * 0.5;
        let dots = |low: f32, high: f32, n: usize| {
            let at = |v: f32| (v * half + n as f32 * 0.5).clamp(0.0, n as f32);
            (at(low) - 1.0).max(0.0) as usize..n.min(at(high) as usize + 2)
        };
        for y in dots(low.y, high.y, self.h) {
            for x in dots(low.x, high.x, self.w) {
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
    /// RGBA8 without smaller levels.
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

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn disc(p: Vec2, at: Vec2, r: f32) -> f32 {
    p.distance(at) - r
}
fn boxy(p: Vec2, at: Vec2, half: Vec2, r: f32) -> f32 {
    let q = (p - at).abs() - half + r;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r
}
fn line(p: Vec2, a: Vec2, b: Vec2, w: f32) -> f32 {
    let (q, d) = (p - a, b - a);
    let t = (q.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (q - d * t).length() - w
}
fn path(p: Vec2, pts: &[(f32, f32)], w: f32) -> f32 {
    pts.windows(2).map(|s| line(p, s[0].into(), s[1].into(), w)).fold(f32::MAX, f32::min)
}
fn poly(p: Vec2, pts: &[(f32, f32)]) -> f32 {
    let (mut d, mut s) = (f32::MAX, 1.0);
    let n = pts.len();
    for i in 0..n {
        let (a, b): (Vec2, Vec2) = (pts[i].into(), pts[(i + n - 1) % n].into());
        let (e, w) = (b - a, p - a);
        let q = w - e * (w.dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0);
        d = d.min(q.length_squared());
        let c = [p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
    }
    s * d.sqrt()
}
/// Part of a ring: from `a` over `sweep` radians, clockwise from the top.
fn arc(p: Vec2, at: Vec2, r: f32, a: f32, sweep: f32, w: f32) -> f32 {
    let q = p - at;
    let turn = (q.x.atan2(-q.y) - a).rem_euclid(std::f32::consts::TAU);
    if turn <= sweep {
        (q.length() - r).abs() - w
    } else {
        let end = |t: f32| at + v(t.sin(), -t.cos()) * r;
        p.distance(end(a)).min(p.distance(end(a + sweep))) - w
    }
}
fn star(p: Vec2, at: Vec2, r: f32, inner: f32, n: usize) -> f32 {
    let pts: Vec<(f32, f32)> = (0..n * 2)
        .map(|i| {
            let a = i as f32 * std::f32::consts::PI / n as f32;
            let k = if i % 2 == 0 { r } else { r * inner };
            (at.x + a.sin() * k, at.y - a.cos() * k)
        })
        .collect();
    poly(p, &pts)
}
fn cut(a: f32, b: f32) -> f32 {
    a.max(-b)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Flag,
    Play,
    Left,
    Right,
    Up,
    Down,
    Menu,
    Close,
    Check,
    Gear,
    Person,
    Trophy,
    Chart,
    Radar,
    Eye,
    Grid,
    Bulb,
    Star,
    Flame,
    Snow,
    Lock,
    Arrow,
    Replay,
    Wood,
    Iron,
    Wedge,
    Putter,
    Hybrid,
    Lesson,
    Bolt,
    Target,
    Drop,
    Swap,
    Minus,
    Plus,
    Home,
    Ruler,
    Swing,
    Clock,
    Bell,
    Heart,
    Boat,
}

/// Every icon, in the order above.
pub const ICONS: [Icon; 42] = {
    use Icon::*;
    [
        Flag, Play, Left, Right, Up, Down, Menu, Close, Check, Gear, Person, Trophy, Chart, Radar, Eye, Grid, Bulb, Star, Flame,
        Snow, Lock, Arrow, Replay, Wood, Iron, Wedge, Putter, Hybrid, Lesson, Bolt, Target, Drop, Swap, Minus, Plus, Home, Ruler,
        Swing, Clock, Bell, Heart, Boat,
    ]
};

pub fn metric_icon(m: Metric) -> Icon {
    use Metric::*;
    match m {
        Rounds | CoursesPlayed | BogeyFreeRounds | BestUnderPar | RoundsUnderPar => Icon::Flag,
        Holes | Pars | ParsInARow | Comebacks => Icon::Check,
        Swings | RangeBalls => Icon::Swing,
        GoodStrikes | PureStrikes | PureInARow => Icon::Bolt,
        Birdies | Eagles | Albatrosses | BirdiesInARow => Icon::Star,
        Aces | LongestHoleOut | ChipIns | ClosestPin | PinsHit => Icon::Target,
        FairwaysHit | GreensHit | GreensInARow => Icon::Arrow,
        LongestDrive | TotalDistance => Icon::Ruler,
        SandSaves | HoleOutsFromSand => Icon::Wedge,
        DryRounds => Icon::Drop,
        ActiveMinutes => Icon::Clock,
        RingsClosed | PerfectWeeks | WeekStreak => Icon::Flame,
        ChallengesDone | DailyEvents | TourWins | MatchWins | Level => Icon::Trophy,
        GolfersUsed => Icon::Person,
        SensorSwings | SensorRounds => Icon::Radar,
        ClubsUsed => Icon::Iron,
        WindyRounds => Icon::Arrow,
        Photos => Icon::Eye,
        PuttsHoled | LongestPutt | OnePuttsInARow => Icon::Putter,
    }
}

/// A picture that is always the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Emblem,
    Ball,
    Dial,
    Needle,
    Icon(Icon),
    /// What for, and how good. The worst is still to be won.
    Medal(Icon, usize),
    /// A hole from above.
    Plan(usize),
}

/// What the first picture needs.
pub fn first() -> Vec<Piece> {
    [Piece::Emblem, Piece::Ball, Piece::Dial, Piece::Needle].into_iter().chain(ICONS.map(Piece::Icon)).collect()
}

/// The file with the plans of its holes in a packed course.
pub const PLANS: &str = "art/plans.bin";

/// What only later pages show.
pub fn later(course: &Course) -> Vec<Piece> {
    let mut icons: Vec<Icon> = fairwhirl_content::awards::achievements().iter().map(|a| metric_icon(a.metric)).collect();
    icons.sort_by_key(|i| *i as u8);
    icons.dedup();
    let medals = icons.into_iter().flat_map(|i| (0..5).map(move |t| Piece::Medal(i, t)));
    medals.chain((0..course.holes.len()).map(Piece::Plan)).collect()
}

/// Colours of the ribbons.
const RIBBONS: [u32; 4] = [0xFF5A4E, 0x12B5A6, 0x2E8BFF, 0x7B5CD6];

impl Piece {
    pub fn draw(self, course: &Course) -> Canvas {
        match self {
            Self::Emblem => emblem(512),
            Self::Ball => spin_ball(),
            Self::Dial => dial(),
            Self::Needle => needle(),
            Self::Icon(i) => icon(i),
            Self::Medal(i, tier) => medal(i, tier, hex(RIBBONS[i as usize % RIBBONS.len()])),
            Self::Plan(hole) => plan(course, hole, 224, 388),
        }
    }
}

/// Distance to the shape of an icon. White; the interface tints it.
fn shape(i: Icon, p: Vec2) -> f32 {
    use Icon::*;
    let c = Vec2::ZERO;
    match i {
        Flag => {
            let pole = line(p, v(-0.42, -0.78), v(-0.42, 0.78), 0.075);
            let cloth = poly(p, &[(-0.36, -0.78), (0.70, -0.40), (-0.36, 0.0)]) - 0.04;
            pole.min(cloth).min(boxy(p, v(-0.42, 0.78), v(0.34, 0.07), 0.07))
        }
        Play => poly(p, &[(-0.42, -0.62), (0.66, 0.0), (-0.42, 0.62)]) - 0.10,
        Left => path(p, &[(0.28, -0.60), (-0.34, 0.0), (0.28, 0.60)], 0.14),
        Right => path(p, &[(-0.28, -0.60), (0.34, 0.0), (-0.28, 0.60)], 0.14),
        Up => path(p, &[(-0.60, 0.28), (0.0, -0.34), (0.60, 0.28)], 0.14),
        Down => path(p, &[(-0.60, -0.28), (0.0, 0.34), (0.60, -0.28)], 0.14),
        Menu => [-0.48, 0.0, 0.48].map(|y| line(p, v(-0.62, y), v(0.62, y), 0.11)).into_iter().fold(9.0, f32::min),
        Close => line(p, v(-0.50, -0.50), v(0.50, 0.50), 0.13).min(line(p, v(0.50, -0.50), v(-0.50, 0.50), 0.13)),
        Check => path(p, &[(-0.58, 0.04), (-0.16, 0.46), (0.60, -0.44)], 0.14),
        Gear => {
            let a = p.y.atan2(p.x);
            let teeth = (p.length() - 0.62 - 0.14 * ((a * 8.0).cos() * 3.0).clamp(-1.0, 1.0)).max(-1.0);
            cut(teeth * 0.8, disc(p, c, 0.28))
        }
        Person => disc(p, v(0.0, -0.36), 0.34)
            .min(cut(boxy(p, v(0.0, 0.66), v(0.62, 0.52), 0.5), boxy(p, v(0.0, 1.2), v(2.0, 0.42), 0.0))),
        Trophy => {
            let cup = cut(boxy(p, v(0.0, -0.38), v(0.44, 0.62), 0.42), boxy(p, v(0.0, -1.2), v(2.0, 0.46), 0.0));
            let ears = (disc(p, v(0.0, -0.44), 0.62).abs() - 0.075).max(-p.y - 0.70).max(p.y + 0.10).max(0.40 - p.x.abs());
            cup.min(ears).min(line(p, v(0.0, 0.1), v(0.0, 0.52), 0.10)).min(boxy(p, v(0.0, 0.66), v(0.42, 0.12), 0.06))
        }
        Chart => [(-0.52, 0.10), (0.0, -0.28), (0.52, -0.66)]
            .map(|(x, top)| boxy(p, v(x, (top + 0.70) * 0.5), v(0.17, (0.70 - top) * 0.5), 0.08))
            .into_iter()
            .fold(9.0, f32::min),
        Radar => {
            let w = |r: f32| arc(p, v(0.0, 0.42), r, -0.80, 1.60, 0.085);
            disc(p, v(0.0, 0.42), 0.17).min(w(0.50)).min(w(0.82)).min(w(1.12))
        }
        Eye => {
            let lens = disc(p, v(0.0, 0.56), 0.98).max(disc(p, v(0.0, -0.56), 0.98));
            cut(lens, disc(p, c, 0.33)).min(disc(p, c, 0.18))
        }
        Grid => {
            let g = |q: f32| [-0.56, 0.0, 0.56].map(|x| (q - x).abs()).into_iter().fold(9.0, f32::min) - 0.06;
            g(p.x).min(g(p.y)).max(boxy(p, c, v(0.72, 0.72), 0.12))
        }
        Bulb => {
            let glass = disc(p, v(0.0, -0.26), 0.50).min(boxy(p, v(0.0, 0.22), v(0.24, 0.20), 0.06));
            glass.min(boxy(p, v(0.0, 0.56), v(0.24, 0.07), 0.06)).min(boxy(p, v(0.0, 0.78), v(0.14, 0.06), 0.06))
        }
        Star => star(p, v(0.0, 0.05), 0.80, 0.46, 5) - 0.05,
        Flame => {
            let out = poly(
                p,
                &[
                    (0.05, -0.86),
                    (0.34, -0.42),
                    (0.56, 0.06),
                    (0.52, 0.50),
                    (0.24, 0.80),
                    (-0.24, 0.80),
                    (-0.54, 0.48),
                    (-0.52, 0.04),
                    (-0.32, -0.20),
                    (-0.18, 0.02),
                    (-0.10, -0.40),
                ],
            );
            let hot = poly(p, &[(0.04, 0.02), (0.24, 0.36), (0.12, 0.64), (-0.14, 0.64), (-0.24, 0.38)]);
            cut(out - 0.05, hot - 0.03)
        }
        Snow => (0..3)
            .map(|k| {
                let q = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_3).rotate(p);
                let q = v(q.x, q.y.abs());
                line(q, c, v(0.0, 0.78), 0.07).min(line(v(q.x.abs(), q.y), v(0.0, 0.42), v(0.22, 0.64), 0.06))
            })
            .fold(9.0, f32::min),
        Lock => boxy(p, v(0.0, 0.26), v(0.52, 0.44), 0.12)
            .min((boxy(p, v(0.0, -0.26), v(0.31, 0.46), 0.31).abs() - 0.085).max(p.y - 0.0)),
        Arrow => line(p, v(0.0, 0.70), v(0.0, -0.30), 0.13).min(poly(p, &[(0.0, -0.84), (0.46, -0.16), (-0.46, -0.16)]) - 0.04),
        Replay => arc(p, c, 0.56, 0.9, 5.0, 0.11).min(poly(p, &[(0.18, -0.94), (0.74, -0.48), (0.10, -0.16)]) - 0.02),
        Wood | Hybrid => {
            let fat = if i == Wood { 1.0 } else { 0.78 };
            let head = boxy(p, v(0.10, 0.46), v(0.62, 0.32 * fat), 0.30 * fat);
            head.min(line(p, v(-0.40, 0.36), v(-0.62, -0.80), 0.08))
        }
        Iron => {
            poly(p, &[(-0.46, 0.44), (0.50, -0.06), (0.66, 0.10), (0.56, 0.68), (-0.40, 0.70)]).min(line(
                p,
                v(-0.44, 0.54),
                v(-0.60, -0.80),
                0.08,
            )) - 0.03
        }
        Wedge => {
            poly(p, &[(-0.46, 0.40), (0.34, -0.28), (0.66, -0.06), (0.62, 0.66), (-0.36, 0.74)]).min(line(
                p,
                v(-0.44, 0.54),
                v(-0.60, -0.80),
                0.08,
            )) - 0.04
        }
        Putter => boxy(p, v(0.02, 0.58), v(0.66, 0.17), 0.07).min(path(
            p,
            &[(-0.34, 0.50), (-0.34, 0.24), (-0.52, 0.0), (-0.52, -0.82)],
            0.075,
        )),
        Lesson => {
            let cap = poly(p, &[(0.0, -0.60), (0.86, -0.20), (0.0, 0.20), (-0.86, -0.20)]);
            let band = poly(p, &[(-0.46, 0.10), (0.0, 0.32), (0.46, 0.10), (0.46, 0.44), (0.0, 0.64), (-0.46, 0.44)]);
            cap.min(band).min(line(p, v(0.74, -0.14), v(0.74, 0.40), 0.05)) - 0.02
        }
        Bolt => poly(p, &[(0.16, -0.86), (-0.50, 0.12), (-0.04, 0.12), (-0.16, 0.86), (0.50, -0.14), (0.04, -0.14)]) - 0.03,
        Target => (disc(p, c, 0.66).abs() - 0.09).min(disc(p, c, 0.36).abs() - 0.08).min(disc(p, c, 0.12)),
        Drop => {
            let round = disc(p, v(0.0, 0.24), 0.52);
            round.min(poly(p, &[(0.0, -0.80), (0.46, 0.02), (-0.46, 0.02)]) - 0.02)
        }
        Swap => path(p, &[(-0.62, -0.32), (0.56, -0.32)], 0.10)
            .min(poly(p, &[(0.40, -0.66), (0.80, -0.32), (0.40, 0.02)]))
            .min(path(p, &[(0.62, 0.36), (-0.56, 0.36)], 0.10))
            .min(poly(p, &[(-0.40, 0.02), (-0.80, 0.36), (-0.40, 0.70)])),
        Minus => line(p, v(-0.50, 0.0), v(0.50, 0.0), 0.13),
        Plus => line(p, v(-0.50, 0.0), v(0.50, 0.0), 0.13).min(line(p, v(0.0, -0.50), v(0.0, 0.50), 0.13)),
        Home => {
            let roof = poly(p, &[(0.0, -0.76), (0.84, 0.0), (-0.84, 0.0)]) - 0.03;
            cut(roof.min(boxy(p, v(0.0, 0.36), v(0.58, 0.42), 0.05)), boxy(p, v(0.0, 0.52), v(0.16, 0.30), 0.04))
        }
        Ruler => {
            let bar = boxy(p, c, v(0.86, 0.34), 0.08);
            let ticks =
                [-0.56, -0.28, 0.0, 0.28, 0.56].map(|x| line(p, v(x, -0.40), v(x, -0.06), 0.045)).into_iter().fold(9.0, f32::min);
            cut(bar, ticks)
        }
        Swing => {
            let trail = arc(p, v(0.10, -0.06), 0.66, 2.6, 3.3, 0.09);
            trail.min(disc(p, v(0.36, 0.60), 0.19))
        }
        Clock => (disc(p, c, 0.68).abs() - 0.09).min(path(p, &[(0.0, -0.40), (0.0, 0.04), (0.28, 0.22)], 0.08)),
        Bell => {
            let body = disc(p, v(0.0, -0.18), 0.46).min(boxy(p, v(0.0, 0.16), v(0.46, 0.32), 0.04)).min(boxy(
                p,
                v(0.0, 0.46),
                v(0.66, 0.08),
                0.08,
            ));
            body.min(disc(p, v(0.0, 0.70), 0.15))
        }
        Heart => {
            let q = v(p.x.abs(), p.y);
            disc(q, v(0.34, -0.26), 0.38).min(poly(p, &[(-0.66, -0.06), (0.0, 0.74), (0.66, -0.06), (0.0, -0.30)]))
        }
        Boat => {
            let hull = poly(p, &[(-0.78, 0.36), (0.78, 0.36), (0.48, 0.74), (-0.52, 0.74)]) - 0.04;
            let sails = poly(p, &[(0.04, -0.80), (0.66, 0.16), (0.04, 0.16)])
                .min(poly(p, &[(-0.14, -0.50), (-0.14, 0.16), (-0.60, 0.16)]));
            hull.min(sails - 0.03)
        }
    }
}

fn icon(i: Icon) -> Canvas {
    let mut c = Canvas::new(96, 96);
    c.fill(|p| shape(i, p), |_| [1.0; 4]);
    c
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

const METALS: [(u32, u32, u32); 5] = [
    (0xC9D1DE, 0xAAB4C6, 0x8C98AE),
    (0xF0B27A, 0xC9783C, 0x8E4B1E),
    (0xF4F8FF, 0xB9C5D8, 0x78879F),
    (0xFFE48A, 0xF2B01E, 0xB37406),
    (0xD9FFFB, 0x4FD8CE, 0x137F80),
];

/// A medal. Tier 0 is still to be won.
fn medal(i: Icon, tier: usize, band: Ink) -> Canvas {
    let mut c = Canvas::new(192, 192);
    let (light, mid, dark) = METALS[tier.min(4)];
    let (light, mid, dark) = (hex(light), hex(mid), hex(dark));
    let band = if tier == 0 { hex(0xDDE3EC) } else { band };
    for s in [-1.0f32, 1.0] {
        c.fill(
            |p| poly(v(p.x * s, p.y), &[(0.02, -0.98), (0.42, -0.98), (0.20, -0.10), (-0.18, -0.10)]),
            |p| {
                blend(
                    band,
                    [band[0] * 0.72, band[1] * 0.72, band[2] * 0.72, 1.0],
                    if s > 0.0 { 0.0 } else { 0.8 } + (p.x * 9.0).sin() * 0.0,
                )
            },
        );
        c.fill(|p| line(v(p.x * s, p.y), v(0.22, -0.98), v(0.01, -0.10), 0.035), |_| [1.0, 1.0, 1.0, 0.55]);
    }
    let at = v(0.0, 0.26);
    c.fill(|p| star(p, at + v(0.0, 0.03), 0.74, 0.90, 16), |_| [0.05, 0.10, 0.20, 0.18]);
    c.fill(|p| star(p, at, 0.72, 0.92, 16) - 0.01, |p| blend(light, dark, p.y * 0.75 + 0.20));
    c.fill(|p| disc(p, at, 0.60), |p| blend(dark, light, p.y * 0.75 + 0.25));
    c.fill(|p| disc(p, at, 0.555), |p| blend(light, mid, (p.y - p.x * 0.4) * 0.8 + 0.25));
    let g = move |p: Vec2| (p - at) / 0.36;
    if tier > 0 {
        c.fill(|p| shape(i, g(p - v(0.0, 0.022))) * 0.36, |_| [1.0, 1.0, 1.0, 0.65]);
    }
    c.fill(
        |p| shape(i, g(p)) * 0.36,
        |p| if tier == 0 { hex(0x8C98AE) } else { blend(dark, [dark[0] * 0.6, dark[1] * 0.6, dark[2] * 0.6, 1.0], p.y) },
    );
    if tier > 0 {
        // A gleam across the metal.
        c.fill(|p| disc(p, at, 0.555).max(((p.x + p.y * 0.5) + 0.22).abs() - 0.07), |_| [1.0, 1.0, 1.0, 0.20]);
    }
    c
}

/// Three rings, outer first, each a share of its goal.
pub fn rings(share: [f32; 3], inks: [Ink; 3], px: usize) -> Canvas {
    let mut c = Canvas::new(px, px);
    for i in 0..3 {
        let (r, w) = (0.86 - i as f32 * 0.255, 0.108);
        let ink = inks[i];
        c.fill(|p| (p.length() - r).abs() - w, |_| [ink[0], ink[1], ink[2], 0.20]);
        let s = share[i].clamp(0.0, 1.0);
        if s > 0.004 {
            let sweep = s * std::f32::consts::TAU * 0.9999;
            c.fill(
                |p| arc(p, Vec2::ZERO, r, 0.0, sweep, w),
                |p| {
                    let t = p.x.atan2(-p.y).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
                    let t = if t > s + 0.06 { 0.0 } else { t };
                    let bright = [ink[0] * 0.55 + 0.45, ink[1] * 0.55 + 0.45, ink[2] * 0.55 + 0.45, 1.0];
                    blend(ink, bright, t * 0.55)
                },
            );
        }
    }
    c
}

/// Round dial with ticks, for the wind.
fn dial() -> Canvas {
    let mut c = Canvas::new(192, 192);
    c.fill(|p| p.length() - 0.97, |_| [0.055, 0.106, 0.20, 0.82]);
    c.fill(|p| (p.length() - 0.94).abs() - 0.025, |_| [1.0, 1.0, 1.0, 0.35]);
    for k in 0..24 {
        let a = k as f32 * std::f32::consts::TAU / 24.0;
        let d = v(a.sin(), -a.cos());
        let long = if k % 6 == 0 { 0.72 } else { 0.80 };
        c.fill(|p| line(p, d * long, d * 0.86, if k % 6 == 0 { 0.022 } else { 0.012 }), |_| [1.0, 1.0, 1.0, 0.55]);
    }
    c
}

/// Arrow for the dial, pointing up.
fn needle() -> Canvas {
    let mut c = Canvas::new(192, 192);
    c.fill(
        |p| {
            poly(p, &[(0.0, -0.66), (0.34, 0.12), (0.12, 0.06), (0.12, 0.56), (-0.12, 0.56), (-0.12, 0.06), (-0.34, 0.12)]) - 0.03
        },
        |_| [1.0; 4],
    );
    c
}

/// A shaded ball for choosing shape and spin.
fn spin_ball() -> Canvas {
    let mut c = Canvas::new(256, 256);
    c.fill(
        |p| p.length() - 0.96,
        |p| {
            let z = (1.0 - p.length_squared()).max(0.0).sqrt();
            let l = Vec3::new(p.x, p.y, z).dot(Vec3::new(-0.45, -0.62, 0.64)).max(0.0);
            blend(hex(0x9FB0CC), hex(0xFFFFFF), 0.25 + l * 0.85)
        },
    );
    c.fill(
        |p| {
            let z = (1.0 - p.length_squared()).max(0.0).sqrt();
            let q = Quat::from_rotation_x(0.35) * Vec3::new(p.x, p.y, z);
            let mut d = 9.0f32;
            for row in -4i32..=4 {
                let lat = row as f32 * 0.32;
                let n = (19.0 * lat.cos()).max(1.0) as i32;
                for k in 0..n {
                    let lon = (k as f32 + 0.5 * (row & 1) as f32) / n as f32 * std::f32::consts::TAU;
                    d = d.min(q.distance(Vec3::new(lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos())) - 0.085);
                }
            }
            d.max(p.length() - 0.94)
        },
        |_| [0.42, 0.51, 0.67, 0.30],
    );
    for a in [0.0f32, 1.0] {
        let d = v(a, 1.0 - a);
        c.fill(|p| line(p, d * -0.80, d * 0.80, 0.008), |_| [0.055, 0.106, 0.20, 0.35]);
    }
    c
}

/// Metres between heights that show every hollow there is on a plan.
const COARSE: f64 = 1.5;

/// The hole from above, tee at the bottom.
fn plan(course: &Course, hole: usize, w: usize, h: usize) -> Canvas {
    let mut p = Painter::new(course, hole, w, h);
    while p.rows() {}
    p.done()
}

/// Draws a plan of any size a few rows at a time, so that it can be given up half way.
pub struct Painter {
    c: Canvas,
    land: Land,
    mid: DVec2,
    /// Metres in a dot.
    scale: f64,
    /// Dots to the place whose height gives the shade.
    off: usize,
    /// Heights of as many rows below, the nearest first.
    low: VecDeque<Vec<f32>>,
    /// Dots between places that are looked at in any case. Only near an edge every dot is.
    step: usize,
    /// Those of the last row, and how many rows of them are left.
    knots: Vec<Spot>,
    left: usize,
}

impl Painter {
    pub fn new(course: &Course, hole: usize, w: usize, h: usize) -> Self {
        let land = Land::of(course, hole);
        let axis = land.axis();
        let len = axis.length();
        let ends = [axis.at(0.0), axis.at(len * 0.5), axis.at(len)];
        let lo = ends.iter().fold(DVec2::MAX, |a, b| a.min(*b));
        let hi = ends.iter().fold(DVec2::MIN, |a, b| a.max(*b));
        let scale = ((hi.y - lo.y + 70.0) / h as f64).max((hi.x - lo.x + 70.0) / w as f64);
        let off = ((3.0 / scale).round() as usize).max(1);
        let step = ((COARSE / scale) as usize).max(1);
        let left = (h + off).div_ceil(step);
        let c = Canvas::new(w, h);
        let mut p = Self { c, mid: (lo + hi) * 0.5, scale, off, low: VecDeque::new(), step, knots: vec![], left, land };
        p.knots = p.knots_at(left);
        p
    }

    fn spot(&self, x: usize, y: usize) -> Spot {
        let (w, h) = (self.c.w as f64, self.c.h as f64);
        self.land.spot(self.mid + DVec2::new(x as f64 + 0.5 - w * 0.5, y as f64 + 0.5 - h * 0.5) * self.scale)
    }
    fn knots_at(&self, row: usize) -> Vec<Spot> {
        (0..=(self.c.w + self.off).div_ceil(self.step)).map(|i| self.spot(i * self.step, row * self.step)).collect()
    }

    /// Draws some more rows from the bottom up. `false` when all are there.
    pub fn rows(&mut self) -> bool {
        let Some(row) = self.left.checked_sub(1) else { return false };
        self.left = row;
        let (w, h, step) = (self.c.w, self.c.h, self.step);
        let low = std::mem::take(&mut self.knots);
        let top = self.knots_at(row);
        // No edge comes into a square whose corners are all farther away than this. Ragged ones are not quite
        // as far as they say.
        let near = (self.scale * (step as f64 * 1.1 + 0.5)) as f32;
        let plain: Vec<bool> = (0..top.len() - 1)
            .map(|i| {
                [&top[i], &top[i + 1], &low[i], &low[i + 1]]
                    .iter()
                    .all(|s| [s.fairway, s.path, s.tee, s.green, s.bunker, s.shore].iter().all(|d| d.abs() > near))
            })
            .collect();
        for y in (row * step..(row + 1) * step).rev().filter(|y| *y < h + self.off) {
            let fy = (y - row * step) as f32 / step as f32;
            let mut heights = Vec::with_capacity(w + self.off);
            for x in 0..w + self.off {
                let (i, fx) = (x / step, (x % step) as f32 / step as f32);
                let s = match plain[i] || x % step == 0 && y % step == 0 {
                    true => {
                        let m = |f: fn(&Spot) -> f32| {
                            let (a, b) = (f(&top[i]), f(&low[i]));
                            let (a, b) = (a + (f(&top[i + 1]) - a) * fx, b + (f(&low[i + 1]) - b) * fx);
                            a + (b - a) * fy
                        };
                        Spot { height: m(|s| s.height), fairway: m(|s| s.fairway), shore: m(|s| s.shore), ..top[i] }
                    }
                    false => self.spot(x, y),
                };
                heights.push(s.height);
                if x < w && y < h {
                    self.c.px[y * w + x] = self.ink(&s, s.height - self.low[self.off - 1][x + self.off]);
                }
            }
            self.low.push_front(heights);
            self.low.truncate(self.off);
        }
        self.knots = top;
        true
    }

    /// `drop` is the way down to where the light comes from.
    fn ink(&self, s: &Spot, drop: f32) -> Ink {
        let scale = self.scale as f32;
        let e = |d: f32| (0.5 - d / scale).clamp(0.0, 1.0);
        let shade = (drop * 0.15 / (self.off as f32 * scale)).clamp(-0.12, 0.12);
        let mut o = blend(hex(0x4F9A3C), hex(0x2F7A34), (s.fairway - 8.0) / 40.0);
        o = blend(o, hex(0x8ED04B), e(s.fairway));
        o = blend(o, hex(0xE8DFC6), e(s.path) * 0.8);
        o = blend(o, hex(0xA6E05A), e(s.tee));
        o = blend(o, hex(0xC4F07A), e(s.green));
        o = blend(o, hex(0xF6E7BE), e(s.bunker));
        o = [o[0] + shade, o[1] + shade, o[2] + shade, 1.0];
        o = blend(o, blend(hex(0x4FC3DD), hex(0x1D7FB8), -s.shore / 60.0), e(s.shore));
        [o[0], o[1], o[2], 1.0]
    }

    /// With the flag and the tee, which grow with the plan.
    pub fn done(self) -> Canvas {
        let mut c = self.c;
        let half = c.w.min(c.h) as f32 * 0.5;
        let on = |p: DVec2| {
            let q = (p - self.mid) / self.scale;
            v(q.x as f32, q.y as f32) / half
        };
        let (g, t) = (on(self.land.green_at()), on(self.land.axis().at(0.0)));
        let k = 1.0 / 112.0;
        let flag = [g - v(2.0, 15.0) * k, g + v(11.0, 2.0) * k];
        c.part(flag, |p| line(p, g, g - v(0.0, 13.0 * k), 0.9 * k), |_| [1.0; 4]);
        c.part(
            flag,
            |p| poly(p, &[(g.x, g.y - 13.0 * k), (g.x + 9.0 * k, g.y - 10.0 * k), (g.x, g.y - 7.0 * k)]),
            |_| hex(0xFF5A4E),
        );
        c.part([t - 4.0 * k, t + 4.0 * k], |p| disc(p, t, 3.0 * k), |_| [1.0; 4]);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_have_the_right_side() {
        assert!(poly(v(0.0, 0.0), &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]) < 0.0);
        assert!(poly(v(2.0, 0.0), &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]) > 0.0);
        assert!(arc(v(0.5, 0.0), Vec2::ZERO, 0.5, 0.0, 3.0, 0.1) < 0.0);
        assert!(arc(v(-0.5, 0.0), Vec2::ZERO, 0.5, 0.0, 3.0, 0.1) > 0.0);
    }

    /// To leave out places far from an edge changes nothing that anybody could see.
    #[test]
    fn a_quick_plan_is_as_good_as_a_slow_one() {
        let course = &fairwhirl_content::courses()[0];
        for hole in [2, 13] {
            let quick = plan(course, hole, 675, 1170);
            let mut p = Painter::new(course, hole, 675, 1170);
            (p.step, p.left) = (1, 1170 + p.off);
            p.knots = p.knots_at(p.left);
            while p.rows() {}
            let slow = p.done();
            let off = |(a, b): (&Ink, &Ink)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
            let all: Vec<f32> = quick.px.iter().zip(&slow.px).map(off).collect();
            let (most, mean) = (all.iter().copied().fold(0.0, f32::max), all.iter().sum::<f32>() / all.len() as f32);
            assert!(most < 0.05 && mean < 0.001, "hole {hole}: at most {most}, {mean} on average");
        }
    }

    /// Seen from as far away, a large plan is the small one: nothing moves or changes its size.
    #[test]
    fn a_plan_of_any_size_shows_the_same() {
        let course = &fairwhirl_content::courses()[0];
        for hole in [0, 6] {
            let (small, large) = (plan(course, hole, 224, 388), plan(course, hole, 672, 1164));
            let mut off = 0.0;
            for (i, a) in small.px.iter().enumerate() {
                let (x, y) = (i % 224 * 3, i / 224 * 3);
                let all = (0..9).map(|k| large.px[(y + k / 3) * 672 + x + k % 3]);
                let b = all.fold([0.0; 4], |s: Ink, c| std::array::from_fn(|i| s[i] + c[i] / 9.0));
                off += (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() / 3.0;
            }
            let off = off / small.px.len() as f32;
            assert!(off < 0.01, "hole {hole}: {off}");
            let red = |c: &Canvas| c.px.iter().map(|c| (c[0] - c[1] - 0.1).max(0.0)).sum::<f32>() / c.px.len() as f32;
            assert!((red(&large) / red(&small) - 1.0).abs() < 0.1, "hole {hole}: {} and {}", red(&small), red(&large));
        }
    }
}
