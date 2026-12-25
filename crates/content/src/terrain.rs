// SPDX-License-Identifier: Apache-2.0
//! Builds the land of a hole. The same baked fields feed the ball physics and
//! the picture, so what you see is what the ball hits.

use crate::{
    course::{Hole, Kind},
    shape::{Line, chaikin, fbm, mix, noise, outline, smin, smooth},
};
use fairwhirl_core::{Ground, Rng, Surface, ground::Post, round::HoleFacts};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

/// Cell size of the baked grid, metres.
pub const CELL: f64 = 1.0;
/// Cells along one side of a tile of drawn land.
pub const TILE: usize = 32;
/// Past this far from the line of play the ball is out of bounds.
pub const BOUNDS: f64 = 85.0;
pub const FIRST_CUT: f64 = 2.2;
pub const FRINGE: f64 = 1.4;
const LIGHT_ROUGH: f64 = 20.0;
const TEE: DVec2 = DVec2::new(4.6, 6.5);

/// Everything known about one spot. Distances are negative inside.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub height: f32,
    pub fairway: f32,
    pub green: f32,
    pub bunker: f32,
    pub tee: f32,
    pub path: f32,
    /// Distance inland from the shore, negative at sea.
    pub shore: f32,
    /// Offset from the centre line, for the mowing stripes.
    pub side: f32,
    /// Distance from the line of play.
    pub off: f32,
    /// 1 on a beach, 0 on a cliff.
    pub beach: f32,
}

/// The land as a formula. Works anywhere, so distant hills use it too.
#[derive(Clone, Debug)]
pub struct Land {
    seed: u64,
    fairway: Line,
    axis: Line,
    rise: Vec<(DVec2, f64)>,
    path: Line,
    sea: Vec<Vec<DVec2>>,
    ponds: Vec<(Vec<DVec2>, f64)>,
    beaches: Vec<(DVec2, f64)>,
    hills: Vec<(DVec2, f64, f64)>,
    bunkers: Vec<Dip>,
    green: GreenShape,
    tee_height: f64,
}

#[derive(Clone, Copy, Debug)]
struct Dip {
    at: DVec2,
    size: DVec2,
    turn: DVec2,
    depth: f64,
    seed: u64,
}

#[derive(Clone, Debug)]
struct GreenShape {
    at: DVec2,
    size: DVec2,
    turn: DVec2,
    height: f64,
    lift: f64,
    fall: DVec2,
    swells: Vec<(DVec2, f64, f64)>,
    seed: u64,
}

pub fn world(at: (f64, f64)) -> DVec2 {
    DVec2::new(at.0, -at.1)
}

fn facing(degrees: f64) -> DVec2 {
    let a = degrees.to_radians();
    DVec2::new(libm::cos(a), libm::sin(a))
}

/// Distance to a wobbly ellipse, negative inside.
fn blob(p: DVec2, at: DVec2, size: DVec2, turn: DVec2, seed: u64, wobble: f64) -> f64 {
    let q = p - at;
    let q = DVec2::new(q.dot(turn), q.perp_dot(turn));
    let a = libm::atan2(q.y / size.y, q.x / size.x);
    let s = seed as f64;
    let w = 1.0
        + wobble * (0.55 * libm::sin(2.0 * a + s) + 0.45 * libm::sin(3.0 * a + s * 1.7) + 0.25 * libm::sin(5.0 * a + s * 2.3));
    let r = (q / size).length();
    if r < 1e-6 {
        return -size.min_element();
    }
    // Distance along the ray from the middle, eased by how round the shape is.
    let edge = q.length() / r * w;
    (q.length() - edge) * mix(1.0, size.min_element() / edge, 0.4 * (1.0 - r).clamp(0.0, 1.0))
}

impl GreenShape {
    fn distance(&self, p: DVec2) -> f64 {
        blob(p, self.at, self.size, self.turn, self.seed, 0.10)
    }
    fn height(&self, p: DVec2) -> f64 {
        let q = p - self.at;
        let mut h = self.height - q.dot(self.fall);
        for (at, r, up) in &self.swells {
            let d = (q - *at).length_squared() / (r * r);
            h += up * libm::exp(-d);
        }
        h
    }
}

impl Land {
    pub fn new(hole: &Hole, seed: u64) -> Self {
        let green_at = world(hole.green.at);
        let fairway = Line::new(&hole.fairway.iter().map(|p| (world((p.0, p.1)), p.2)).collect::<Vec<_>>());
        let mut knots = vec![(DVec2::ZERO, 0.0)];
        knots.extend(
            hole.fairway
                .iter()
                .map(|p| (world((p.0, p.1)), 0.0))
                .filter(|(p, _)| p.length() > 30.0 && p.distance(green_at) > 25.0),
        );
        knots.push((green_at, 0.0));
        let axis = Line::new(&knots);
        let rise = (0..=(axis.length() / 9.0) as usize)
            .map(|i| i as f64 * 9.0)
            .map(|a| (axis.at(a), along_rise(&hole.rise, a)))
            .collect();
        let outline = |p: &Vec<(f64, f64)>| chaikin(&p.iter().map(|q| world(*q)).collect::<Vec<_>>(), 3);
        let g = &hole.green;
        let fall = g.tilt.1.to_radians();
        let mut land = Self {
            seed,
            fairway,
            axis,
            rise,
            path: Line::new(&hole.path.iter().map(|p| (world(*p), 1.3)).collect::<Vec<_>>()),
            sea: hole.sea.iter().map(outline).collect(),
            ponds: hole.ponds.iter().map(|p| (outline(&p.edge), p.level)).collect(),
            beaches: hole.beaches.iter().map(|b| (world((b.0, b.1)), b.2)).collect(),
            hills: hole.hills.iter().map(|h| (world((h.0, h.1)), h.2, h.3)).collect(),
            bunkers: hole
                .bunkers
                .iter()
                .enumerate()
                .map(|(i, b)| Dip {
                    at: world(b.at()),
                    size: DVec2::new(b.size().0, b.size().1),
                    turn: facing(b.turn()),
                    depth: b.depth(),
                    seed: seed.wrapping_add(i as u64 * 13) % 1000,
                })
                .collect(),
            green: GreenShape {
                at: green_at,
                size: DVec2::new(g.size.0, g.size.1),
                turn: facing(g.turn),
                height: 0.0,
                lift: g.lift,
                fall: DVec2::new(libm::sin(fall), -libm::cos(fall)) * g.tilt.0 / 100.0,
                swells: g.swells.iter().map(|s| (world((s.0, s.1)), s.2, s.3 * 0.75)).collect(),
                seed: seed % 1000,
            },
            tee_height: 0.0,
        };
        // Hills lift the whole hole, so a pond rises with its lowest bank.
        for i in 0..land.ponds.len() {
            let low = land.ponds[i].0.iter().map(|p| land.base(*p, 0.1)).fold(f64::MAX, f64::min);
            land.ponds[i].1 = land.ponds[i].1.max(low - 0.9);
        }
        land.green.height = land.base(green_at, 0.2) + g.lift;
        land.tee_height = land.base(DVec2::ZERO, 0.0) + 0.5;
        land
    }

    pub fn axis(&self) -> &Line {
        &self.axis
    }
    pub fn fairway(&self) -> &Line {
        &self.fairway
    }
    pub fn green_at(&self) -> DVec2 {
        self.green.at
    }
    pub fn green_size(&self) -> DVec2 {
        self.green.size
    }
    pub fn ponds(&self) -> &[(Vec<DVec2>, f64)] {
        &self.ponds
    }
    pub fn has_sea(&self) -> bool {
        !self.sea.is_empty()
    }

    /// Land before greens, bunkers and water. `wild` is 0 on mown turf, 1 far away.
    fn base(&self, p: DVec2, wild: f64) -> f64 {
        let (mut sum, mut total) = (0.0, 0.0);
        for (q, h) in &self.rise {
            let w = 1.0 / (p.distance_squared(*q) + 120.0).powi(2);
            sum += h * w;
            total += w;
        }
        let mut h = sum / total;
        h += noise(p / 47.0, self.seed) * mix(0.75, 1.6, wild) + noise(p / 19.0, self.seed + 5) * mix(0.22, 0.6, wild);
        if wild > 0.0 {
            h += (fbm(p / 95.0, 4, self.seed + 9) * 9.0 + 1.6) * wild;
        }
        for (at, r, up) in &self.hills {
            let d = p.distance(*at) / r;
            if d < 2.6 {
                let rough = 1.0 + 0.45 * fbm(p / (r * 0.45), 4, self.seed + 31);
                h += up * libm::exp(-d * d * 1.3) * if *up > 12.0 { rough } else { 1.0 };
            }
        }
        h
    }

    pub fn spot(&self, p: DVec2) -> Spot {
        let f = self.fairway.near(p);
        let axis = self.axis.near(p);
        let fairway = f.distance - f.value + noise(p / 13.0, self.seed + 3) * 1.2 + noise(p / 41.0, self.seed + 4) * 3.2;
        let green = self.green.distance(p);
        let tee = {
            let q = (p.abs() - TEE).max(DVec2::ZERO).length() - 0.8;
            if q > 0.0 { q } else { ((p.abs() - TEE).max_element()).min(0.0) - 0.8 }
        };
        let near = fairway.min(green - 6.0).min(tee - 3.0);
        let wild = smooth(6.0, 70.0, near);
        let mut h = self.base(p, wild);
        // Gentle banks frame the hole.
        h += 1.3 * smooth(4.0, 26.0, near);

        let g = 1.0 - smooth(0.6, 11.0 + self.green.lift.abs() * 3.5, green);
        let t = 1.0 - smooth(0.0, 9.0, tee);
        if t > 0.0 {
            h = mix(h, self.tee_height, t);
        }

        let mut path = 99.0;
        if self.path.points.len() > 1 {
            let n = self.path.near(p);
            path = n.distance - n.value;
        }

        // Shore.
        let sea = self.sea.iter().map(|s| outline(s, p)).fold(f64::MAX, f64::min);
        let mut beach = 0.0f64;
        let mut shore = sea.min(999.0);
        if sea < 400.0 {
            for (at, r) in &self.beaches {
                beach = beach.max(1.0 - smooth(r * 0.75, *r, p.distance(*at)));
            }
            let ragged = fbm(p / 24.0, 3, self.seed + 71) * mix(9.0, 2.0, beach);
            // Never eat into mown turf.
            let c = sea + ragged.max(-(near + 3.0).max(0.0));
            shore = c;
            let width = 8.0 + 0.16 * h.max(0.0);
            let cliff = mix(-7.0 + (c * 0.12).clamp(-20.0, 0.0), h, smooth(-0.5, width, c));
            let sand = if c < 0.0 { c * 0.11 } else { c * 0.075 + ((c - 9.0).max(0.0) / 9.0).powi(2) };
            let sand = smin(h, sand - 0.15, 1.5);
            h = mix(cliff, sand, beach);
        }
        let mut pond = false;
        for (edge, level) in &self.ponds {
            let d = outline(edge, p) + noise(p / 9.0, self.seed + 81) * 0.8;
            if d < 34.0 {
                let bank = level + 0.25 + d.max(0.0) * 0.07 + (d.max(0.0) / 13.0).powi(2);
                let bowl = if d < 0.0 { level + 0.25 + d * 0.32 } else { bank };
                h = mix(bowl.max(level - 3.0), h, smooth(1.0, 34.0, d));
                pond |= d < shore;
                shore = shore.min(d);
            }
        }

        if g > 0.0 && shore > 0.0 {
            // A bank up from a pond, a cliff up from the sea.
            let on = if pond { smooth(0.0, 1.0, shore / (shore + green.max(0.0))) } else { smooth(0.0, 5.0, shore) };
            h = mix(h, self.green.height(p), g * on);
        }

        let mut bunker = 99.0f64;
        for b in &self.bunkers {
            let reach = b.size.max_element() * 1.6 + 5.0;
            if p.distance_squared(b.at) > reach * reach {
                continue;
            }
            let d = blob(p, b.at, b.size, b.turn, b.seed, 0.16);
            if d < bunker {
                bunker = d;
            }
            let bowl = smooth(0.0, 1.0, (-d + 0.35) / (b.size.min_element() * 0.7));
            // Sand never drops below the sea.
            h = (h - b.depth * bowl).max(h.min(0.6));
            h += 0.22 * libm::exp(-(d - 0.9) * (d - 0.9) / 0.9);
        }

        Spot {
            height: h as f32,
            fairway: fairway as f32,
            green: green as f32,
            bunker: bunker as f32,
            tee: tee as f32,
            path: path as f32,
            shore: shore as f32,
            side: f.side as f32,
            off: axis.distance as f32,
            beach: beach as f32,
        }
    }
}

fn along_rise(rise: &[(f64, f64)], a: f64) -> f64 {
    let n = rise.len();
    let i = rise.partition_point(|r| r.0 <= a);
    if i == 0 {
        return rise[0].1;
    }
    if i == n {
        return rise[n - 1].1;
    }
    let k = |j: usize| rise[j.min(n - 1)].1;
    let (p0, p1, p2, p3) = (k(i.saturating_sub(2)), k(i - 1), k(i), k(i + 1));
    let t = (a - rise[i - 1].0) / (rise[i].0 - rise[i - 1].0);
    0.5 * (p1 * 2.0 + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t * t + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t * t * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub kind: Kind,
    pub pos: DVec3,
    pub scale: f64,
    /// Radians.
    pub turn: f64,
    pub variant: u32,
    /// Metres from the middle line of the hole, for scenery.
    pub off: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub pos: DVec3,
    /// Heading they look along.
    pub turn: f64,
    pub seed: u32,
}

/// A hole ready to play and draw.
#[derive(Clone, Debug)]
pub struct HoleMap {
    pub hole: Hole,
    pub land: Land,
    /// Corner of the grid with the lowest x and z.
    pub origin: DVec2,
    pub cols: usize,
    pub rows: usize,
    pub grid: Vec<Spot>,
    pub plants: Vec<Plant>,
    pub people: Vec<Person>,
    pub sites: Vec<(String, DVec3, f64, f64)>,
    pub pin: DVec2,
    near: HashMap<(i32, i32), Vec<u32>>,
}

const HASH_CELL: f64 = 8.0;

impl HoleMap {
    /// `pin` chooses one of the hole's pin positions.
    pub fn new(hole: &Hole, seed: u64, pin: usize) -> Self {
        let land = Land::new(hole, seed);
        let (mut lo, mut hi) = (DVec2::splat(-60.0), DVec2::splat(60.0));
        for p in land.axis.points.iter().chain(&land.fairway.points) {
            lo = lo.min(*p - DVec2::splat(105.0));
            hi = hi.max(*p + DVec2::splat(105.0));
        }
        hi.y = hi.y.min(70.0);
        let origin = (lo / 8.0).floor() * 8.0;
        // Whole tiles, so that the drawn land covers all of it.
        let tiles = |v: f64| (v / CELL / TILE as f64).ceil() as usize * TILE + 1;
        let (cols, rows) = (tiles(hi.x - origin.x), tiles(hi.y - origin.y));
        let mut grid = vec![Spot::default(); cols * rows];
        let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
        std::thread::scope(|s| {
            for (part, chunk) in grid.chunks_mut(cols * rows.div_ceil(jobs)).enumerate() {
                let land = &land;
                s.spawn(move || {
                    let first = part * rows.div_ceil(jobs);
                    for (i, cell) in chunk.iter_mut().enumerate() {
                        let at = DVec2::new((i % cols) as f64, (first + i / cols) as f64);
                        *cell = land.spot(origin + at * CELL);
                    }
                });
            }
        });
        let pins = &hole.green.pins;
        let pin = land.green_at() + world(pins[pin % pins.len()]);
        let mut map = Self {
            hole: hole.clone(),
            land,
            origin,
            cols,
            rows,
            grid,
            plants: Vec::new(),
            people: Vec::new(),
            sites: Vec::new(),
            pin,
            near: HashMap::new(),
        };
        map.sites = hole
            .sites
            .iter()
            .map(|s| {
                let p = world((s.1, s.2));
                let y = map.height(p.x, p.y).max(if map.land.has_sea() { 0.0 } else { f64::MIN });
                (s.0.clone(), DVec3::new(p.x, y, p.y), s.3.to_radians(), s.4)
            })
            .collect();
        map.pin = map.settle_pin(pin);
        map.grow(seed);
        map.gather(seed);
        map
    }

    /// The authored spot, or the flattest one close by.
    fn settle_pin(&self, want: DVec2) -> DVec2 {
        let slope = |p: DVec2| {
            let n = self.normal(p.x, p.y);
            n.x.hypot(n.z) / n.y
        };
        let mut best = (slope(want), want);
        for ring in 1..=10 {
            if best.0 < 0.03 {
                break;
            }
            for i in 0..12 {
                let p = want + DVec2::from_angle(i as f64 * std::f64::consts::FRAC_PI_6) * ring as f64 * 0.6;
                let s = slope(p);
                if self.spot(p.x, p.y).green < -2.8 && s < best.0 {
                    best = (s, p);
                }
            }
        }
        best.1
    }

    pub fn facts(&self) -> HoleFacts {
        HoleFacts { par: self.hole.par, tee: DVec3::new(0.0, self.height(0.0, 0.0), 0.0), pin: self.pin }
    }
    /// Length of the hole along the line of play, metres.
    pub fn length(&self) -> f64 {
        self.land.axis.length()
    }
    fn inside(&self, x: f64, z: f64) -> Option<(usize, usize, f64, f64)> {
        let (u, v) = ((x - self.origin.x) / CELL, (z - self.origin.y) / CELL);
        let ok = u >= 1.0 && v >= 1.0 && u < (self.cols - 3) as f64 && v < (self.rows - 3) as f64;
        ok.then(|| (u as usize, v as usize, u.fract(), v.fract()))
    }
    pub fn covers(&self, x: f64, z: f64) -> bool {
        self.inside(x, z).is_some()
    }
    pub fn spot(&self, x: f64, z: f64) -> Spot {
        let Some((i, j, fu, fv)) = self.inside(x, z) else {
            return self.land.spot(DVec2::new(x, z));
        };
        let (fu, fv) = (fu as f32, fv as f32);
        let at = |a: usize, b: usize| &self.grid[(j + b) * self.cols + i + a];
        let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
        let m = |f: fn(&Spot) -> f32| {
            let top = f(a) + (f(b) - f(a)) * fu;
            let low = f(c) + (f(d) - f(c)) * fu;
            top + (low - top) * fv
        };
        Spot {
            height: self.height(x, z) as f32,
            fairway: m(|s| s.fairway),
            green: m(|s| s.green),
            bunker: m(|s| s.bunker),
            tee: m(|s| s.tee),
            path: m(|s| s.path),
            shore: m(|s| s.shore),
            side: m(|s| s.side),
            off: m(|s| s.off),
            beach: m(|s| s.beach),
        }
    }

    fn clear(&self, p: DVec2, room: f64) -> bool {
        let s = self.spot(p.x, p.y);
        let r = room as f32;
        // Keep the view from the tee open.
        let view = p.y < 6.0 && p.x.abs() < 7.0 + (-p.y).max(0.0) * 0.16 && s.off < 16.0;
        s.fairway > r + 1.5
            && s.green > r + 4.0
            && s.bunker > r * 0.6 + 0.8
            && s.tee > r + 4.0
            && s.path > r * 0.4 + 0.6
            && s.shore > 2.5
            && self.water(p.x, p.y).is_none()
            && self.normal(p.x, p.y).y > 0.72
            && !view
            && self.sites.iter().all(|q| DVec2::new(q.1.x, q.1.z).distance(p) > 5.0 + room)
    }

    fn plant(&mut self, kind: Kind, p: DVec2, r: &mut Rng) {
        self.plants.push(Plant {
            kind,
            pos: DVec3::new(p.x, self.height(p.x, p.y), p.y),
            scale: r.range(0.8, 1.22),
            turn: r.range(0.0, std::f64::consts::TAU),
            variant: r.next_u64() as u32,
            off: 0.0,
        });
    }

    fn grow(&mut self, seed: u64) {
        let mut r = Rng::new(seed).fork(0x7EE5);
        let hole = self.hole.clone();
        let mut taken: HashMap<(i32, i32), Vec<(DVec2, f64)>> = HashMap::new();
        let cell = |p: DVec2| ((p.x / 6.0).floor() as i32, (p.y / 6.0).floor() as i32);
        let mut fits = |p: DVec2, room: f64| {
            let c = cell(p);
            for i in -2..=2 {
                for j in -2..=2 {
                    if let Some(v) = taken.get(&(c.0 + i, c.1 + j))
                        && v.iter().any(|(q, s)| q.distance(p) < room + s)
                    {
                        return false;
                    }
                }
            }
            taken.entry(c).or_default().push((p, room));
            true
        };
        for row in &hole.rows {
            let (a, b) = (world(row.from), world(row.to));
            let n = (a.distance(b) / row.gap.max(0.4)).round().max(1.0) as usize;
            for i in 0..=n {
                let p = a.lerp(b, i as f64 / n as f64) + DVec2::new(r.normal(), r.normal()) * row.gap * 0.04;
                if self.clear(p, 0.5) && fits(p, 0.2) {
                    self.plant(row.kind, p, &mut r);
                }
            }
        }
        for w in &hole.woods {
            let (at, turn) = (world(w.at), facing(w.turn));
            for _ in 0..w.n {
                let kind = w.mix[r.below(w.mix.len())];
                let b = kind.build();
                let room = if kind.is_tree() { b.crown * 0.62 } else { b.crown * 0.5 };
                for _ in 0..12 {
                    let a = r.range(0.0, std::f64::consts::TAU);
                    let q = DVec2::new(libm::cos(a), libm::sin(a)) * r.unit().sqrt() * DVec2::new(w.size.0, w.size.1);
                    let p = at + turn * q.x + turn.perp() * q.y;
                    if self.clear(p, b.crown * 0.7) && fits(p, room) {
                        self.plant(kind, p, &mut r);
                        break;
                    }
                }
            }
        }
        for (i, p) in self.plants.iter().enumerate() {
            let b = p.kind.build();
            if b.leaves * b.crown < 0.6 && b.trunk == 0.0 {
                continue;
            }
            let reach = b.crown * p.scale;
            let lo = (DVec2::new(p.pos.x, p.pos.z) - reach) / HASH_CELL;
            let hi = (DVec2::new(p.pos.x, p.pos.z) + reach) / HASH_CELL;
            for x in lo.x.floor() as i32..=hi.x.floor() as i32 {
                for z in lo.y.floor() as i32..=hi.y.floor() as i32 {
                    self.near.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
    }

    fn gather(&mut self, seed: u64) {
        let mut r = Rng::new(seed).fork(0xC20D);
        for (x, d, n) in self.hole.crowd.clone() {
            let n = n * 3 / 2;
            let c = world((x, d));
            let spread = 1.4 * (n as f64).sqrt();
            let mut placed: Vec<DVec2> = Vec::new();
            for _ in 0..n * 14 {
                if placed.len() >= n as usize {
                    break;
                }
                let q = c + DVec2::new(r.normal() * spread, r.normal() * spread * 0.7);
                let s = self.spot(q.x, q.y);
                let ok = s.fairway > 1.5
                    && s.green > 4.5
                    && s.bunker > 0.8
                    && s.tee > 2.5
                    && s.shore > 3.0
                    && self.normal(q.x, q.y).y > 0.86
                    && placed.iter().all(|p| p.distance(q) > 0.75)
                    && self.post(DVec3::new(q.x, self.height(q.x, q.y) + 0.5, q.y)).is_none();
                if !ok {
                    continue;
                }
                placed.push(q);
                // Look at the nearest part of the hole.
                let near = self.land.axis.near(q);
                let look = self.land.axis.at((near.along - 12.0).max(0.0)) - q;
                self.people.push(Person {
                    pos: DVec3::new(q.x, self.height(q.x, q.y), q.y),
                    turn: libm::atan2(look.x, -look.y) + r.normal() * 0.2,
                    seed: r.next_u64() as u32,
                });
            }
        }
    }

    /// Plants outside the playing grid, for the view only.
    pub fn scenery(&self, reach: f64, step: f64, seed: u64) -> Vec<Plant> {
        let mut r = Rng::new(seed).fork(0x5CE7);
        let mut out = Vec::new();
        let mid = self.land.axis.at(self.length() * 0.5);
        let n = (reach / step) as i32;
        for i in -n..=n {
            for j in -n..=n {
                let p = mid + (DVec2::new(i as f64, j as f64) + DVec2::new(r.range(-0.45, 0.45), r.range(-0.45, 0.45))) * step;
                let (a, b, variant, scale, turn) =
                    (r.unit(), r.unit(), r.next_u64() as u32, r.range(0.8, 1.35), r.range(0.0, std::f64::consts::TAU));
                if p.distance(mid) > reach || self.covers(p.x, p.y) {
                    continue;
                }
                let thick = fbm(p / 130.0, 3, seed + 44) + 0.42;
                if a > thick {
                    continue;
                }
                let s = self.land.spot(p);
                if s.shore < 5.0 || s.height < 1.5 {
                    continue;
                }
                if self.sites.iter().any(|q| DVec2::new(q.1.x, q.1.z).distance(p) < 14.0 * q.3.max(1.0)) {
                    continue;
                }
                let kind = match b {
                    b if b < 0.34 => Kind::Pine,
                    b if b < 0.62 => Kind::Oak,
                    b if b < 0.78 => Kind::Olive,
                    b if b < 0.93 => Kind::Cypress,
                    _ => Kind::Jacaranda,
                };
                out.push(Plant { kind, pos: DVec3::new(p.x, s.height as f64, p.y), scale, turn, variant, off: s.off as f64 });
            }
        }
        out
    }
}

/// Catmull-Rom weights.
fn cubic(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [0.5 * (-t + 2.0 * t2 - t3), 0.5 * (2.0 - 5.0 * t2 + 3.0 * t3), 0.5 * (t + 4.0 * t2 - 3.0 * t3), 0.5 * (-t2 + t3)]
}

impl Ground for HoleMap {
    fn height(&self, x: f64, z: f64) -> f64 {
        let Some((i, j, fu, fv)) = self.inside(x, z) else {
            return self.land.spot(DVec2::new(x, z)).height as f64;
        };
        let (wu, wv) = (cubic(fu), cubic(fv));
        let mut h = 0.0;
        for (b, v) in wv.iter().enumerate() {
            let row = (j + b - 1) * self.cols + i - 1;
            h += v * wu.iter().zip(&self.grid[row..row + 4]).map(|(u, s)| u * s.height as f64).sum::<f64>();
        }
        h
    }
    fn surface(&self, x: f64, z: f64) -> Surface {
        if self.water(x, z).is_some() {
            return Surface::Water;
        }
        let s = self.spot(x, z);
        match () {
            _ if s.bunker < 0.0 => Surface::Sand,
            _ if s.green < 0.0 => Surface::Green,
            _ if s.green < FRINGE as f32 => Surface::Fringe,
            _ if s.tee < 0.0 => Surface::Tee,
            _ if s.path < 0.0 => Surface::Path,
            _ if s.fairway < 0.0 && s.shore > 3.0 => Surface::Fairway,
            _ if self.normal(x, z).y < 0.74 => Surface::Rock,
            _ if s.beach > 0.5 && s.shore < 15.0 => Surface::Beach,
            _ if s.fairway < FIRST_CUT as f32 => Surface::FirstCut,
            _ if (s.fairway as f64) < LIGHT_ROUGH || s.green < 16.0 => Surface::Rough,
            _ => Surface::DeepRough,
        }
    }
    fn water(&self, x: f64, z: f64) -> Option<f64> {
        let h = self.height(x, z);
        if h < 0.0 && self.land.has_sea() {
            return Some(0.0);
        }
        let p = DVec2::new(x, z);
        self.land.ponds.iter().find(|(edge, level)| h < *level && outline(edge, p) < 4.0).map(|(_, level)| *level)
    }
    fn out_of_bounds(&self, x: f64, z: f64) -> bool {
        self.spot(x, z).off as f64 > BOUNDS && self.water(x, z).is_none()
    }
    fn leaves(&self, p: DVec3) -> f64 {
        let key = ((p.x / HASH_CELL).floor() as i32, (p.z / HASH_CELL).floor() as i32);
        let Some(list) = self.near.get(&key) else { return 0.0 };
        let mut most = 0.0f64;
        for i in list {
            let t = &self.plants[*i as usize];
            let b = t.kind.build();
            let (top, base) = (b.height * t.scale, b.base * t.scale);
            let y = p.y - t.pos.y;
            if y < base || y > top {
                continue;
            }
            let v = (y - (top + base) * 0.5) / ((top - base) * 0.5);
            let r = DVec2::new(p.x - t.pos.x, p.z - t.pos.z).length() / (b.crown * t.scale);
            if r * r + v * v < 0.86 {
                most = most.max(b.leaves);
            }
        }
        most
    }
    fn post(&self, p: DVec3) -> Option<Post> {
        let key = ((p.x / HASH_CELL).floor() as i32, (p.z / HASH_CELL).floor() as i32);
        let at = DVec2::new(p.x, p.z);
        self.near.get(&key)?.iter().find_map(|i| {
            let t = &self.plants[*i as usize];
            let b = t.kind.build();
            let centre = DVec2::new(t.pos.x, t.pos.z);
            let (radius, top) = (b.trunk * t.scale + 0.02, t.pos.y + b.height * 0.75 * t.scale);
            (b.trunk > 0.0 && p.y < top && centre.distance_squared(at) < radius * radius).then_some(Post { centre, radius, top })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steepest slope, metres up per metre, on the way into each green.
    #[test]
    fn no_walls_in_front_of_greens() {
        let mut bad = Vec::new();
        for c in crate::courses() {
            for (i, hole) in c.holes.iter().enumerate() {
                let map = HoleMap::new(hole, crate::hole_seed(&c, i), 0);
                // Cliffs belong at the sea.
                let limit = if map.land.has_sea() { 1.6 } else { 0.9 };
                if map.land.has_sea() && [10, 11].contains(&(i + 1)) {
                    continue;
                }
                let mut worst = (0.0f64, DVec2::ZERO);
                for z in 0..map.rows {
                    for x in 0..map.cols {
                        let s = &map.grid[z * map.cols + x];
                        if s.green < 0.5 || s.green > 16.0 || s.bunker < 2.0 || s.shore < 1.5 {
                            continue;
                        }
                        let p = map.origin + DVec2::new(x as f64, z as f64) * CELL;
                        let n = map.normal(p.x, p.y);
                        let up = n.x.hypot(n.z) / n.y;
                        if up > worst.0 {
                            worst = (up, p);
                        }
                    }
                }
                if worst.0 > limit {
                    bad.push(format!("hole {}: {:.2} at {:.0}, {:.0}", i + 1, worst.0, worst.1.x, -worst.1.y));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
