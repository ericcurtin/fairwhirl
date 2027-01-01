// SPDX-License-Identifier: Apache-2.0
//! Builds the land of a hole. The same baked fields feed the ball physics and
//! the picture, so what you see is what the ball hits.

use crate::{
    baked::Baked,
    course::{Country, Course, CoverKind, Green, Hole, Kind, Site},
    shape::{Boxes, Line, chaikin, fbm, mix, noise, outline, smin, smooth, sq},
    solids::Solid,
};
use alloc::{collections::BTreeMap, format, string::String, sync::Arc, vec, vec::Vec};
use fairwhirl_core::{
    Ground, Rng, Surface,
    ground::{Post, Wall},
    round::HoleFacts,
};
use glam::{DVec2, DVec3};

/// Cell size of the baked grid, metres.
pub const CELL: f64 = 1.0;
/// Cells along one side of a tile of drawn land.
pub const TILE: usize = 32;
/// Past this far from the line of play the ball is out of bounds.
pub const BOUNDS: f64 = 85.0;
pub const FIRST_CUT: f64 = 2.2;
pub const FRINGE: f64 = 1.4;
const LIGHT_ROUGH: f64 = 20.0;
/// Grass kept round greens and tees where the country is bare.
pub const COVER_GREEN: f64 = 7.0;
pub const COVER_TEE: f64 = 5.0;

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
    /// 1 on a beach, 0 on a cliff, -1 on rock that was drawn.
    pub beach: f32,
}

impl Spot {
    /// Metres from the nearest mown grass.
    pub fn from_mown(&self) -> f64 {
        self.fairway.min(self.green - 6.0).min(self.tee - 3.0) as f64
    }
}

/// What covers a spot of wild land, each from 0 to 1. Only for the eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wild {
    /// Groves with their shade and undergrowth. Low values are their edge.
    pub wood: f64,
    /// Bare stone that breaks through.
    pub stone: f64,
    /// Meadows that the sun has dried.
    pub dry: f64,
    /// Old terraces with walls.
    pub terrace: f64,
}

/// The land as a formula. Works anywhere, so distant hills use it too.
#[derive(Clone, Debug)]
pub struct Land {
    seed: u64,
    country: Country,
    fairway: Line,
    axis: Line,
    rise: Vec<(DVec2, f64)>,
    path: Line,
    sea: Vec<Vec<DVec2>>,
    ponds: Vec<(Vec<DVec2>, f64)>,
    /// One for each pond, to ask for its edge.
    shores: Vec<Boxes>,
    beaches: Vec<(DVec2, f64)>,
    hills: Vec<(DVec2, f64, f64)>,
    mesas: Vec<(DVec2, f64, f64)>,
    cones: Vec<(DVec2, f64, f64)>,
    bunkers: Vec<Dip>,
    green: GreenShape,
    /// Greens to aim at on the range.
    targets: Vec<GreenShape>,
    /// Back, middle and front. Holes with no room for a shorter one repeat the one behind it.
    tees: Vec<TeeBox>,
    /// Corner, columns and rows of the playing grid.
    grid: (DVec2, usize, usize),
    /// Towns: middle, the way they look, and how high the hill behind them rises.
    towns: Vec<(DVec2, DVec2, f64)>,
    /// Olives grow here, so people have built terraces.
    terraced: bool,
    /// Level ground under big buildings, and how wide its banks are.
    pads: Vec<(TeeBox, f64)>,
    /// A place to play from low by the sea.
    ledge: Option<TeeBox>,
    /// The land of a packed course. Then nothing of the formula counts but the lines.
    baked: Option<Arc<Baked>>,
}

/// Half sizes of the level ground a building needs, and how far its middle lies
/// in front of the building. Clubhouses have a terrace.
fn footprint(site: &str) -> Option<(f64, f64, f64)> {
    Some(match site {
        "clubhouse" => (18.0, 12.5, 3.4),
        "clubhouse_manor" => (25.0, 13.0, 3.4),
        s if s.starts_with("clubhouse_") => (20.0, 13.0, 3.4),
        "castle_ruin" => (21.0, 18.0, 0.0),
        "island_hotel" => (23.0, 10.0, 0.0),
        "walled_garden" => (16.0, 12.0, 0.0),
        "cottages_a" | "cottages_b" => (18.0, 6.0, 0.0),
        "chapel_spire" => (13.0, 7.0, 0.0),
        "halt" => (14.0, 5.0, 0.0),
        "lighthouse_striped" => (13.0, 6.5, 0.0),
        "mill" => (6.5, 5.5, 0.0),
        "mission" => (11.0, 8.0, 0.0),
        "barn_red" => (10.0, 7.0, 0.0),
        "gatehouse" => (9.0, 5.0, 0.0),
        "white_church" => (7.0, 11.0, 0.0),
        "chapel" | "black_church" => (6.0, 8.0, 0.0),
        "windmill" | "pavilion" | "temple" | "adobe_a" | "adobe_b" | "chalet_a" | "chalet_b" => (7.0, 6.5, 0.0),
        "turf_house_a" | "turf_house_b" => (5.5, 4.5, 0.0),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeeBox {
    pub at: DVec2,
    /// Down the hole, length 1.
    pub ahead: DVec2,
    half: DVec2,
    height: f64,
}

impl TeeBox {
    fn distance(&self, p: DVec2) -> f64 {
        let (right, ahead) = self.seen(p);
        let q = DVec2::new(right, ahead).abs() - self.half;
        let out = q.max(DVec2::ZERO).length() - 0.8;
        if out > 0.0 { out } else { q.max_element().min(0.0) - 0.8 }
    }
    /// Metres to the right of and ahead of the middle.
    fn seen(&self, p: DVec2) -> (f64, f64) {
        let q = p - self.at;
        (self.ahead.perp_dot(q), q.dot(self.ahead))
    }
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

/// Dune crests: sharp on top, wide hollows between, 0 to about 1.
fn ridges(p: DVec2, seed: u64) -> f64 {
    let bend = DVec2::new(noise(p * 0.6, seed + 1), noise(p * 0.6, seed + 2)) * 0.5;
    let crest = 1.0 - noise(p + bend, seed).abs() * 1.7;
    sq(crest.max(0.0)) * (0.75 + 0.5 * noise(p * 2.3, seed + 3))
}

/// Mountain ridges, about 0 to 1.3.
pub fn crags(p: DVec2, seed: u64) -> f64 {
    let (mut sum, mut amp, mut q, mut last) = (0.0, 0.62, p, 1.0);
    for i in 0..5 {
        let n = sq((1.0 - noise(q, seed + i * 7).abs() * 1.5).max(0.0));
        sum += n * amp * last;
        last = (n * 1.6).clamp(0.0, 1.0);
        q = q * 2.1 + DVec2::splat(9.7);
        amp *= 0.5;
    }
    sum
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
        if hole.place.is_some() {
            knots.truncate(1);
            knots.extend(hole.way().into_iter().map(|p| (p, 0.0)));
        }
        knots.push((green_at, 0.0));
        let axis = Line::new(&knots);
        let rise = (0..=(if hole.place.is_some() { 0.0 } else { axis.length() } / 9.0) as usize)
            .map(|i| i as f64 * 9.0)
            .map(|a| (axis.at(a), if hole.rise.is_empty() { 0.0 } else { along_rise(&hole.rise, a) }))
            .collect();
        let outline = |p: &Vec<(f64, f64)>| chaikin(&p.iter().map(|q| world(*q)).collect::<Vec<_>>(), 3);
        let places = |v: &[(f64, f64, f64, f64)]| v.iter().map(|h| (world((h.0, h.1)), h.2, h.3)).collect::<Vec<_>>();
        let shape = |g: &Green| {
            let fall = g.tilt.1.to_radians();
            GreenShape {
                at: world(g.at),
                size: DVec2::new(g.size.0, g.size.1),
                turn: facing(g.turn),
                height: 0.0,
                lift: g.lift,
                fall: DVec2::new(libm::sin(fall), -libm::cos(fall)) * g.tilt.0 / 100.0,
                swells: g.swells.iter().map(|s| (world((s.0, s.1)), s.2, s.3 * 0.75)).collect(),
                seed: seed % 1000,
            }
        };
        let mut land = Self {
            seed,
            country: hole.country,
            fairway,
            axis,
            rise,
            path: Line::new(&hole.path.iter().map(|p| (world(*p), 1.3)).collect::<Vec<_>>()),
            sea: hole.sea.iter().map(outline).collect(),
            ponds: hole.ponds.iter().map(|p| (outline(&p.edge), p.level)).collect(),
            shores: hole.ponds.iter().map(|p| Boxes::new(&outline(&p.edge))).collect(),
            beaches: hole.beaches.iter().map(|b| (world((b.0, b.1)), b.2)).collect(),
            hills: places(&hole.hills),
            mesas: places(&hole.mesas),
            cones: places(&hole.cones),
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
            green: shape(&hole.green),
            targets: hole.targets.iter().map(shape).collect(),
            tees: Vec::new(),
            grid: (DVec2::ZERO, 0, 0),
            towns: Vec::new(),
            terraced: hole.undergrowth().is_some(),
            pads: Vec::new(),
            ledge: hole.ledge.map(|l| TeeBox {
                at: world((l.0, l.1)),
                ahead: DVec2::NEG_Y,
                half: DVec2::new(l.2, l.3),
                height: l.4,
            }),
            baked: None,
        };
        let (mut lo, mut hi) = (DVec2::splat(-60.0), DVec2::splat(60.0));
        for p in land.axis.points.iter().chain(&land.fairway.points) {
            lo = lo.min(*p - DVec2::splat(105.0));
            hi = hi.max(*p + DVec2::splat(105.0));
        }
        hi.y = hi.y.min(70.0);
        let origin = (lo / 8.0).floor() * 8.0;
        // Whole tiles, so that the drawn land covers all of it.
        let tiles = |v: f64| libm::ceil(v / CELL / TILE as f64) as usize * TILE + 1;
        land.grid = (origin, tiles(hi.x - origin.x), tiles(hi.y - origin.y));
        if let Some(place) = &hole.place {
            // Tees look along the line of play.
            let look = |at: DVec2| {
                let along = land.axis.near(at).along;
                (land.axis.at(along + 12.0) - land.axis.at(along)).normalize_or(DVec2::NEG_Y)
            };
            let half = DVec2::new(3.8, 4.6);
            land.tees =
                place.tees.iter().map(|t| world(*t)).map(|at| TeeBox { at, ahead: look(at), half, height: 0.0 }).collect();
            land.tees.truncate(3);
            while let (1 | 2, Some(last)) = (land.tees.len(), land.tees.last().copied()) {
                land.tees.push(last);
            }
            return land;
        }
        // Hills lift the whole hole, so a pond rises with its lowest bank.
        for i in 0..land.ponds.len() {
            let low = land.ponds[i].0.iter().map(|p| land.base(*p, 0.1)).fold(f64::MAX, f64::min);
            land.ponds[i].1 = land.ponds[i].1.max(low - 0.9);
        }
        land.green.height = land.base(green_at, 0.2) + hole.green.lift;
        for i in 0..land.targets.len() {
            let t = &land.targets[i];
            land.targets[i].height = land.base(t.at, 0.2) + t.lift;
        }
        let back = TeeBox {
            at: DVec2::ZERO,
            ahead: DVec2::NEG_Y,
            half: hole.tee.map_or(DVec2::new(4.6, 6.5), DVec2::from),
            height: land.base(DVec2::ZERO, 0.0) + 0.5,
        };
        land.tees = vec![back];
        land.pads.extend(land.ledge.map(|l| (l, 17.0)));
        for shares in if hole.par == 3 { [(0.09, 0.22), (0.23, 0.40)] } else { [(0.07, 0.15), (0.17, 0.27)] } {
            let room = if hole.tee.is_none() { land.room_for_tee(shares) } else { None };
            let next = room.unwrap_or(land.tees[land.tees.len() - 1]);
            land.tees.push(next);
        }
        for Site(name, x, y, turn, k) in &hole.sites {
            if name == "harbour_small" {
                // Its middle is in the water; the land comes down to the quay behind it.
                let ahead = DVec2::new(libm::sin(turn.to_radians()), -libm::cos(turn.to_radians()));
                let quay =
                    TeeBox { at: world((*x, *y)) - ahead * 9.0 * *k, ahead, half: DVec2::new(25.0, 5.0) * *k, height: 1.6 * *k };
                land.pads.push((quay, 34.0));
                continue;
            }
            let Some((wide, deep, front)) = footprint(name) else { continue };
            let ahead = DVec2::new(libm::sin(turn.to_radians()), -libm::cos(turn.to_radians()));
            let at = world((*x, *y)) + ahead * front * *k;
            let half = DVec2::new(wide, deep) * *k;
            if land.spot(at).shore < 1.0 {
                continue;
            }
            // Dug in at the back more than built up at the front.
            let edge = [-1.0, 0.0, 1.0].map(|s| at + ahead * half.y + ahead.perp() * half.x * s);
            let step = if front > 0.0 { 0.4 } else { 0.1 };
            let height = edge.iter().map(|p| land.spot(*p).height as f64).sum::<f64>() / 3.0 + step;
            land.pads.push((TeeBox { at, ahead, half, height }, if front > 0.0 { 26.0 } else { 8.0 + wide * 0.6 }));
        }
        for Site(_, x, y, turn, _) in hole.sites.iter().filter(|s| is_town(&s.0)) {
            let (at, ahead) = (world((*x, *y)), facing(*turn));
            let rise = land.spot(at - ahead * 45.0).height - land.spot(at + ahead * 25.0).height;
            land.towns.push((at, ahead, (30.0 - rise as f64).clamp(0.0, 30.0)));
        }
        land
    }

    /// The land of a hole of a course, packed or by the formula.
    pub fn of(course: &Course, hole: usize) -> Self {
        let h = &course.holes[hole];
        let land = Self::new(h, crate::hole_seed(course, hole));
        let Some((pack, place)) = course.pack.as_ref().zip(h.place.as_ref()) else { return land };
        let (low, cols, rows) = land.grid;
        let high = low + DVec2::new((cols - 1) as f64, (rows - 1) as f64) * CELL;
        // Its parts were looked at before the file was put on the shelf.
        match pack.land().ok().and_then(|p| Baked::new(p, place, low, high)) {
            Some(b) => land.on(b),
            None => land,
        }
    }

    /// What it reads from a packed course.
    pub fn baked(&self) -> Option<&Baked> {
        self.baked.as_deref()
    }

    fn on(mut self, baked: Baked) -> Self {
        self.ponds = baked.ponds();
        self.shores = self.ponds.iter().map(|(edge, _)| Boxes::new(edge)).collect();
        self.baked = Some(Arc::new(baked));
        for i in 0..self.tees.len() {
            self.tees[i].height = self.spot(self.tees[i].at).height as f64;
        }
        self
    }

    /// Metres from the playing grid, less than 0 within it.
    pub fn outside(&self, p: DVec2) -> f64 {
        let (corner, cols, rows) = self.grid;
        let far = corner + DVec2::new((cols - 1) as f64, (rows - 1) as f64) * CELL;
        let d = (corner - p).max(p - far);
        d.max(DVec2::ZERO).length() + d.max_element().min(0.0)
    }

    /// The hills that towns are built on, with ribs of rock. They end before the playing grid.
    fn town_hills(&self, p: DVec2) -> f64 {
        let mut h = 0.0;
        for (at, ahead, up) in &self.towns {
            let q = p - (*at - *ahead * 62.0);
            let d = DVec2::new(q.dot(*ahead) / 78.0, q.dot(ahead.perp()) / 112.0).length();
            if *up > 0.0 && d < 2.4 {
                let rib = 0.45 + 0.75 * crags(p / 74.0, self.seed + 35);
                h += up * libm::exp(-d * d * 1.1) * mix(1.0, rib, smooth(0.35, 0.9, d));
            }
        }
        if h > 0.0 { h * smooth(4.0, 120.0, self.outside(p)) } else { 0.0 }
    }

    /// Spurs and gullies in the sides of round hills. They end before the playing grid too.
    fn folds(&self, p: DVec2) -> f64 {
        let deep = |(at, r, up): &(DVec2, f64, f64)| {
            let d = p.distance(*at) / r;
            if *up > 12.0 && *up < 200.0 && d < 2.2 { (up * 0.22).min(15.0) * libm::exp(-sq(d) * 0.8) } else { 0.0 }
        };
        let much = self.hills.iter().map(deep).fold(0.0, f64::max) * self.country.relief.min(1.0);
        if much < 0.1 {
            return 0.0;
        }
        much * (crags(p / 96.0, self.seed + 37) - 0.42) * smooth(4.0, 90.0, self.outside(p))
    }

    /// A level, dry spot for a shorter tee, between two shares of the length.
    fn room_for_tee(&self, (from, to): (f64, f64)) -> Option<TeeBox> {
        let half = DVec2::new(3.8, 4.6);
        let long = self.axis.length();
        let mut best: Option<(f64, TeeBox)> = None;
        for i in 0..=16 {
            let along = long * mix(from, to, i as f64 / 16.0);
            let ahead = (self.axis.at(along + 12.0) - self.axis.at(along)).normalize_or(DVec2::NEG_Y);
            for side in [0.0, 5.0, -5.0, 9.0, -9.0, 14.0, -14.0] {
                let at = self.axis.at(along) - ahead.perp() * side;
                let corners = [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
                    .map(|(x, z)| self.spot(at - ahead.perp() * half.x * x + ahead * half.y * z));
                let dry =
                    corners.iter().all(|s| s.shore > 10.0 && s.bunker > 3.0 && s.path > 0.8 && s.green > 22.0 && s.tee > 5.0);
                let heights = corners.map(|s| s.height);
                let (low, high) =
                    (heights.iter().fold(f32::MAX, |a, b| a.min(*b)), heights.iter().fold(f32::MIN, |a, b| a.max(*b)));
                let tilt = (high - low) as f64;
                if !dry || tilt > 2.4 {
                    continue;
                }
                // Beside or short of the fairway if possible.
                let mown = corners.iter().any(|s| s.fairway < 1.0) as i32 as f64;
                let cost = tilt + side.abs() * 0.06 + (i as f64 - 8.0).abs() * 0.06 + mown * 1.5;
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    let height = corners[0].height as f64 + 0.25 + tilt * 0.2;
                    best = Some((cost, TeeBox { at, ahead, half, height }));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn tees(&self) -> &[TeeBox] {
        &self.tees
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
        self.baked.as_ref().map_or(!self.sea.is_empty(), |b| b.sea)
    }

    /// Level of the pond over ground of height `h` at `p`. Where several meet, as in a steep creek, the nearest one counts.
    fn pond(&self, p: DVec2, h: f64) -> Option<f64> {
        let off = |i: usize, most: f64| self.shores[i].outline(&self.ponds[i].0, p, most).unwrap_or(f64::MAX);
        let mut all = self.ponds.iter().enumerate();
        let mut best = all.find_map(|(i, (_, level))| {
            let bank = self.bank(*level);
            (h < *level).then(|| (off(i, bank), i)).filter(|b| b.0 < bank)
        })?;
        for i in 0..self.ponds.len() {
            let d = off(i, best.0.max(0.0));
            if (d, i) < best {
                best = (d, i);
            }
        }
        Some(self.ponds[best.1].1).filter(|level| h < *level)
    }

    /// How far past its edge a pond wets lower ground. Banks made by `base` need some metres, and a pond as low as the
    /// sea goes over into it. Measured ground beside a raised pond is dry, however low it lies.
    pub fn bank(&self, level: f64) -> f64 {
        if self.baked.is_none() || (self.has_sea() && level < 0.6) { 4.0 } else { 1.0 }
    }

    /// Land before greens, bunkers and water. `wild` is 0 on mown turf, 1 far away.
    fn base(&self, p: DVec2, wild: f64) -> f64 {
        let (mut sum, mut total) = (0.0, 0.0);
        for (q, h) in &self.rise {
            let w = 1.0 / sq(p.distance_squared(*q) + 120.0);
            sum += h * w;
            total += w;
        }
        let mut h = sum / total;
        let c = &self.country;
        h += (noise(p / 47.0, self.seed) * mix(0.75, 1.6, wild) + noise(p / 19.0, self.seed + 5) * mix(0.22, 0.6, wild)) * c.roll;
        if wild > 0.0 {
            h += (fbm(p / 95.0, 4, self.seed + 9) * 9.0 + 1.6) * wild * c.relief;
            if c.dunes > 0.0 {
                h += c.dunes * ridges(p / 58.0, self.seed + 21) * wild;
            }
        }
        for (at, r, up) in &self.hills {
            let d = p.distance(*at) / r;
            if d < 2.6 {
                let rough = 1.0 + 0.45 * fbm(p / (r * 0.45), 4, self.seed + 31);
                // Mountains have ridges, hills are round.
                let peak = smooth(150.0, 300.0, *up);
                let rough =
                    if peak > 0.0 { mix(rough, 0.35 + 0.95 * crags(p / (r * 0.62), self.seed + 33), peak) } else { rough };
                h += up * libm::exp(-d * d * 1.3) * if *up > 12.0 { rough } else { 1.0 };
            }
        }
        for (at, r, up) in &self.mesas {
            let d = p.distance(*at) / r;
            if d < 1.9 {
                let d = d + 0.22 * fbm(p / (r * 0.5), 3, self.seed + 41);
                // Steep sides on a skirt of rubble.
                let wall = 1.0 - smooth(0.86, 1.0, d);
                let skirt = sq(1.0 - smooth(0.9, 1.6, d));
                h += up * (0.68 * wall + 0.32 * skirt) * (1.0 + 0.04 * noise(p / 23.0, self.seed + 42));
            }
        }
        for (at, r, up) in &self.cones {
            let d = p.distance(*at) / r;
            if d < 1.6 {
                let side = libm::exp(-d * 2.4) - libm::exp(-1.6 * 2.4);
                let crater = 0.16 * libm::exp(-sq(d / 0.075));
                h += up * (side * 1.02 - crater) * (1.0 + 0.10 * fbm(p / (r * 0.16), 3, self.seed + 45) * smooth(0.05, 0.3, d));
            }
        }
        h
    }

    /// What grows at `p`, so far from mown grass, where the land has a normal that points `up` so much.
    pub fn wild(&self, own: DVec2, from_mown: f64, up: f64) -> Wild {
        // Woods do not change with the hole one sees them from.
        let (p, seed) = self.baked.as_ref().map_or((own, self.seed), |b| (b.out(own), 0xF1A7));
        let c = &self.country;
        let far = smooth(16.0, 38.0, from_mown + noise(p / 17.0, seed + 60) * 6.0);
        if far <= 0.0 {
            return Wild::default();
        }
        // Groves fill whole slopes and end at a ragged edge.
        let grove = fbm(p / 165.0, 4, seed + 44) + (c.thick - 0.42) + noise(p / 26.0, seed + 61) * 0.07;
        let town = self.towns.iter().map(|t| 1.0 - smooth(38.0, 70.0, t.0.distance(own))).fold(0.0, f64::max);
        let wood = smooth(-0.05, 0.13, grove - town * 0.3) * far;
        // Ribs of stone, only where it is steep.
        let rib = 1.0 - noise(p / 88.0 + DVec2::splat(noise(p / 31.0, seed + 62) * 0.3), seed + 63).abs() * 2.4;
        let steep = 1.0 - smooth(0.76, 0.90, up);
        let broken = noise(p / 47.0, seed + 69) * 0.5 + noise(p / 15.0, seed + 64) * 0.35 - 0.30;
        let stone = smooth(0.80, 1.0, rib + broken + steep * 0.60)
            * smooth(0.965, 0.90, up)
            * c.relief.min(1.0)
            * far
            * (1.0 - wood * 0.7);
        let dry = smooth(-0.22, 0.20, noise(p / 120.0, seed + 65) + noise(p / 33.0, seed + 66) * 0.3) * far * (1.0 - wood);
        // Where it was drawn there is little of it elsewhere.
        let dry = self.baked.as_ref().and_then(|b| b.waste(own)).map_or(dry, |w| (dry * 0.3).max(w));
        let tilt = smooth(0.995, 0.975, up) * smooth(0.80, 0.88, up);
        let terrace =
            if self.terraced { smooth(0.02, 0.16, noise(p / 210.0, seed + 67)) * tilt * far * (1.0 - wood) } else { 0.0 };
        Wild { wood, stone, dry, terrace }
    }

    /// Where bushes stand together on open land, from 0 to 1.
    fn scrub(&self, p: DVec2) -> f64 {
        smooth(-0.02, 0.40, noise(p / 27.0, self.seed + 70) * 0.6 + noise(p / 83.0, self.seed + 71) * 0.6)
    }

    pub fn spot(&self, p: DVec2) -> Spot {
        if let Some(b) = &self.baked {
            let f = b.find(p);
            let side = if self.fairway.points.len() > 1 { &self.fairway } else { &self.axis }.near(p).side;
            return Spot {
                height: f.height as f32,
                fairway: f.fairway as f32,
                green: f.green as f32,
                bunker: f.bunker as f32,
                tee: f.tee as f32,
                path: f.path as f32,
                shore: f.shore as f32,
                side: side as f32,
                off: self.axis.near(p).distance as f32,
                beach: f.beach as f32,
            };
        }
        let f = self.fairway.near(p);
        let axis = self.axis.near(p);
        let fairway = f.distance - f.value + noise(p / 13.0, self.seed + 3) * 1.2 + noise(p / 41.0, self.seed + 4) * 3.2;
        let (flag, green) = (self.targets.iter().map(|t| (t, t.distance(p))))
            .fold((&self.green, self.green.distance(p)), |a, b| if b.1 < a.1 { b } else { a });
        let tee = self.tees.iter().map(|t| t.distance(p)).fold(f64::MAX, f64::min);
        let near = fairway.min(green - 6.0).min(tee - 3.0);
        let wild = smooth(6.0, 70.0, near);
        let mut h = self.base(p, wild);
        // Gentle banks frame the hole.
        h += 1.3 * smooth(4.0, 26.0, near);
        h += self.town_hills(p) + self.folds(p);

        for (b, bank) in &self.pads {
            let t = 1.0 - smooth(0.0, *bank, b.distance(p));
            if t > 0.0 {
                h = mix(h, b.height, t * smooth(2.0, 12.0, near));
            }
        }

        let g = 1.0 - smooth(0.6, 11.0 + flag.lift.abs() * 3.5, green);
        for b in &self.tees {
            let t = 1.0 - smooth(0.0, 9.0, b.distance(p));
            if t > 0.0 {
                h = mix(h, b.height, t);
            }
        }

        let mut path = 99.0;
        if self.path.points.len() > 1 {
            let n = self.path.near(p);
            path = n.distance - n.value;
        }

        // Shore.
        let ledge = self.ledge.map_or(f64::MAX, |l| l.distance(p));
        let mut sea = self.sea.iter().map(|s| outline(s, p)).fold(f64::MAX, f64::min);
        if let Some(l) = self.ledge.filter(|_| ledge < 25.0) {
            // It lies in front of the cliff, with nothing higher beside it.
            let low = mix(l.height, h, smooth(0.0, 14.0, sea));
            h = mix(low, h, smooth(10.0, 25.0, ledge));
            sea = sea.max(10.0 - ledge);
        }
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
            let sand = if c < 0.0 { c * 0.11 } else { c * 0.075 + sq((c - 9.0).max(0.0) / 9.0) };
            let sand = smin(h, sand - 0.15, 1.5);
            h = mix(cliff, sand, beach);
        }
        let mut pond = false;
        for (edge, level) in &self.ponds {
            let d = outline(edge, p) + noise(p / 9.0, self.seed + 81) * 0.8;
            if d < 34.0 {
                let bank = level + 0.25 + d.max(0.0) * 0.07 + sq(d.max(0.0) / 13.0);
                let bowl = if d < 0.0 { level + 0.25 + d * 0.32 } else { bank };
                h = mix(bowl.max(level - 3.0), h, smooth(1.0, 34.0, d));
                pond |= d < shore;
                shore = shore.min(d);
            }
        }

        if g > 0.0 && shore > 0.0 {
            // A bank up from a pond, a cliff up from the sea.
            let on = if pond { smooth(0.0, 1.0, shore / (shore + green.max(0.0))) } else { smooth(0.0, 5.0, shore) };
            h = mix(h, flag.height(p), g * on);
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
            tee: tee.min(ledge) as f32,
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
    /// Posts with a rope between them, in front of large galleries.
    pub ropes: Vec<Vec<DVec3>>,
    pub sites: Vec<(String, DVec3, f64, f64)>,
    /// Those of them that a ball cannot pass.
    pub solids: Vec<Solid>,
    /// Houses of the towns, well away from play: model, place, heading, size.
    pub homes: Vec<(String, DVec3, f64, f64)>,
    /// Trees between those houses.
    gardens: Vec<Plant>,
    pub pin: DVec2,
    near: BTreeMap<(i32, i32), Vec<u32>>,
}

/// A house: model, place, heading, size.
pub type Home = (String, DVec3, f64, f64);

const HASH_CELL: f64 = 8.0;

/// Whether a site stands for a whole town, which is put up house by house.
pub fn is_town(site: &str) -> bool {
    matches!(site, "village_a" | "village_b")
}

/// Set pieces somebody put down, not buildings or land.
const SMALL: [&str; 5] = ["bench", "parasol", "wall", "cart", "jetty"];

/// Whether `p` is in the way of a ball played from `from` to `to`. The lane is `room` wide on
/// each side and grows by `wild` for every metre, as bad shots do.
pub fn in_way(from: DVec2, to: DVec2, p: DVec2, room: f64, wild: f64) -> bool {
    let line = to - from;
    let long = line.length().max(1e-6);
    let q = p - from;
    let (along, side) = (q.dot(line) / long, q.perp_dot(line).abs() / long);
    along > 0.0 && along < long && side < room + wild * along
}

/// Fills a grid from the column and row of each cell.
pub(crate) fn fill<T: Send>(grid: &mut [T], cols: usize, at: impl Fn(usize, usize) -> T + Sync) {
    let part = |first: usize, rows: &mut [T]| {
        for (i, cell) in rows.iter_mut().enumerate() {
            *cell = at(i % cols, first + i / cols);
        }
    };
    #[cfg(feature = "std")]
    std::thread::scope(|s| {
        let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
        let rows = (grid.len() / cols).div_ceil(jobs);
        let part = &part;
        for (i, chunk) in grid.chunks_mut(cols * rows).enumerate() {
            s.spawn(move || part(i * rows, chunk));
        }
    });
    #[cfg(not(feature = "std"))]
    part(0, grid);
}

/// Where the flag of a target stands.
fn first_pin(g: &Green) -> DVec2 {
    world(g.at) + g.pins.first().map_or(DVec2::ZERO, |p| world(*p))
}

impl HoleMap {
    /// A hole of a course, from its packed land if it has one. `pin` chooses one of the pin positions.
    pub fn of(course: &Course, hole: usize, pin: usize) -> Self {
        Self::made(&course.holes[hole], crate::hole_seed(course, hole), pin, Land::of(course, hole))
    }

    /// The same by the formula.
    pub fn new(hole: &Hole, seed: u64, pin: usize) -> Self {
        Self::made(hole, seed, pin, Land::new(hole, seed))
    }

    fn made(hole: &Hole, seed: u64, pin: usize, land: Land) -> Self {
        let (origin, cols, rows) = land.grid;
        let mut grid = vec![Spot::default(); cols * rows];
        fill(&mut grid, cols, |i, j| land.spot(origin + DVec2::new(i as f64, j as f64) * CELL));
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
            ropes: Vec::new(),
            sites: Vec::new(),
            solids: Vec::new(),
            homes: Vec::new(),
            gardens: Vec::new(),
            pin,
            near: BTreeMap::new(),
        };
        map.sites = hole
            .sites
            .iter()
            .map(|s| {
                let p = world((s.1, s.2));
                // Boats and bridges stand at the height of the water.
                let y = map.water(p.x, p.y).unwrap_or_else(|| map.height(p.x, p.y));
                (s.0.clone(), DVec3::new(p.x, y, p.y), s.3.to_radians(), s.4)
            })
            .collect();
        if let Some(b) = map.land.baked.clone() {
            map.take(&b);
        }
        map.solids = map.sites.iter().filter_map(|(name, at, turn, k)| Solid::new(name, *at, *turn, *k)).collect();
        if map.land.baked.is_none() {
            map.pin = map.settle_pin(pin);
            map.grow(seed);
        }
        map.sort_plants();
        map.gather(seed);
        map.settle_towns(seed);
        map
    }

    /// Plants and buildings of a packed course, as far as they can be seen from this hole.
    fn take(&mut self, b: &Baked) {
        let mid = self.land.axis.at(self.length() * 0.5);
        let (names, all) = &b.pack.plants;
        let kinds: Vec<_> = names.iter().map(|n| Kind::named(n)).collect();
        for t in all {
            let (p, Some((kind, shape))) = (b.own(t.at), kinds[t.name as usize]) else { continue };
            let variant = (t.at.x * 100.0) as i64 as u32 ^ ((t.at.y * 100.0) as i64 as u32).rotate_left(13);
            let variant = variant.wrapping_mul(0x9E37_79B9);
            // Up to four shapes, or six, are chosen by the rest of a division.
            let variant = shape.map_or(variant, |s| variant % 100_000 * 12 + s);
            // Far away every third tree is enough.
            let away = p.distance(mid);
            if away > 2400.0 || (away > 1000.0 && !(kind.is_tree() && (t.at.x as i64 + t.at.y as i64) % 3 == 0)) {
                continue;
            }
            let near = t.solid && self.covers(p.x, p.y);
            let plant = Plant {
                kind,
                pos: DVec3::new(p.x, self.height(p.x, p.y), p.y),
                scale: t.scale,
                // The wind has bent all of them the same way, whichever way a hole goes.
                turn: -b.heading(t.turn),
                variant,
                off: if near { 0.0 } else { self.land.axis.near(p).distance },
            };
            if near { &mut self.plants } else { &mut self.gardens }.push(plant);
        }
        let (names, all) = &b.pack.buildings;
        for t in all {
            let (p, name) = (b.own(t.at), &names[t.name as usize]);
            if p.distance(mid) > 1800.0 {
                continue;
            }
            let y = self.water(p.x, p.y).unwrap_or_else(|| self.height(p.x, p.y));
            let thing = (name.clone(), DVec3::new(p.x, y, p.y), b.heading(t.turn), t.scale);
            if name.starts_with("town_") {
                if name == "town_church" {
                    self.land.towns.push((p, DVec2::NEG_Y, 0.0));
                }
                self.homes.push(thing);
            } else {
                self.sites.push(thing);
            }
        }
    }

    fn settle_towns(&mut self, seed: u64) {
        let mut r = Rng::new(seed).fork(0x7083);
        for (at, ahead, _) in if self.land.baked.is_some() { vec![] } else { self.land.towns.clone() } {
            let (homes, gardens) = self.town(at, ahead, &mut r);
            self.homes.extend(homes);
            self.gardens.extend(gardens);
        }
    }

    /// The houses of a town in rows along the slope, with gardens between them and a church above.
    pub fn town(&self, at: DVec2, ahead: DVec2, r: &mut Rng) -> (Vec<Home>, Vec<Plant>) {
        const WIDE: [f64; 12] = [8.4, 6.4, 10.5, 7.4, 9.6, 6.8, 11.5, 5.6, 8.2, 9.0, 7.2, 12.5];
        const ROWS: [(f64, f64); 7] =
            [(30.0, 26.0), (19.0, 40.0), (8.0, 47.0), (-3.0, 44.0), (-14.0, 36.0), (-25.0, 26.0), (-36.0, 15.0)];
        let mut green = Vec::new();
        let mut taken: Vec<(DVec2, f64)> = Vec::new();
        let height = |p: DVec2| self.spot(p.x, p.y).height as f64;
        let uphill = |p: DVec2| {
            DVec2::new(
                height(p + DVec2::X * 4.0) - height(p - DVec2::X * 4.0),
                height(p + DVec2::Y * 4.0) - height(p - DVec2::Y * 4.0),
            ) / 8.0
        };
        let heading = |look: DVec2| libm::atan2(look.x, -look.y);
        let mut homes = Vec::new();
        let mut gardens = Vec::new();
        let church = at - ahead * 26.0;
        if self.land.spot(church).shore > 12.0 && self.land.spot(church).from_mown() > 85.0 {
            taken.push((church, 11.0));
            homes.push(("town_church".into(), DVec3::new(church.x, height(church) + 0.4, church.y), heading(ahead), 1.0));
        }
        let mut last = 99;
        for (front, reach) in ROWS {
            let start = at + ahead * (front + r.range(-1.5, 1.5)) + ahead.perp() * r.range(-7.0, 7.0);
            for side in [1.0, -1.0] {
                let (mut p, mut along) = (start + ahead.perp() * side * 2.0, 0.0);
                let end = reach * r.range(0.75, 1.2);
                while along < end {
                    let (model, pause, lone, by, lean) = (r.below(12), r.unit(), r.unit(), r.unit(), r.range(-0.30, 0.30));
                    let model = if model == last { (model + 5) % 12 } else { model };
                    let half = WIDE[model] * 0.5;
                    let up = uphill(p);
                    // Along the slope, but not away from the rest of the row.
                    let level = up.perp() * (up.perp().dot(ahead.perp()) * side).signum();
                    let step =
                        (level.normalize_or_zero() * (up.length() * 5.0).min(1.3) + ahead.perp() * side).normalize_or(DVec2::X);
                    p += step * half;
                    along += half;
                    let s = self.spot(p.x, p.y);
                    let look = (ahead - up.normalize_or_zero() * (up.length() * 2.0).min(1.0)).normalize_or(ahead);
                    let fits = s.shore > 10.0 && s.height > 2.5 && up.length() < 0.95 && s.from_mown() > 75.0;
                    let free = taken.iter().all(|(q, room)| q.distance(p) > room + half - 0.4)
                        && self.sites.iter().all(|s| is_town(&s.0) || DVec2::new(s.1.x, s.1.z).distance(p) > 15.0)
                        && self.plants.iter().all(|t| {
                            let room = if t.kind.is_tree() { t.kind.build().crown * t.scale * 0.6 } else { 0.0 };
                            DVec2::new(t.pos.x, t.pos.z).distance(p) > half + 1.0 + room
                        });
                    if fits && free && pause > 0.16 + 0.55 * sq(along / end) {
                        taken.push((p, half));
                        last = model;
                        homes.push((
                            format!("town_{model:02}"),
                            DVec3::new(p.x, s.height as f64 + 0.3, p.y),
                            heading(look) + lean,
                            0.94 + 0.16 * by,
                        ));
                        // A tree by the door, or in the garden next to it.
                        if lone < 0.4 {
                            gardens.push((p + look * 5.4 + look.perp() * (half * (by - 0.5) * 1.6), by));
                        }
                    } else if fits && free && by < 0.6 {
                        let q = p + look * 3.0;
                        gardens.push((p - look * 0.5, lone));
                        gardens.push((p + look.perp() * half * 0.9 + look, by));
                        homes.push(("town_wall".into(), DVec3::new(q.x, height(q) + 0.2, q.y), heading(look), 0.8 + 0.4 * lone));
                    }
                    let gap = if lone < 0.5 { 0.2 } else { 0.6 + 5.0 * (lone - 0.5) };
                    p += step * (half + gap);
                    along += half + gap;
                }
            }
        }
        for (p, by) in gardens {
            let s = self.spot(p.x, p.y);
            if s.shore < 8.0 || taken.iter().any(|(q, room)| q.distance(p) < room.min(5.0)) {
                continue;
            }
            let of = |k: Kind| self.hole.scenery.iter().any(|s| s.0 == k);
            let (kind, scale) = match () {
                _ if by < 0.35 && of(Kind::Cypress) => (Kind::Cypress, 0.50 + by),
                _ if by < 0.75 && of(Kind::Olive) => (Kind::Olive, 0.55 + by * 0.3),
                _ => (Kind::Bush, 1.1),
            };
            let (pos, off) = (DVec3::new(p.x, s.height as f64, p.y), s.off as f64);
            green.push(Plant { kind, pos, scale, turn: by * 40.0, variant: (by * 1e4) as u32, off });
        }
        (homes, green)
    }

    /// The authored spot, or the flattest one close by.
    fn settle_pin(&self, want: DVec2) -> DVec2 {
        let slope = |p: DVec2| {
            let n = self.normal(p.x, p.y);
            libm::hypot(n.x, n.z) / n.y
        };
        let mut best = (slope(want), want);
        for ring in 1..=10 {
            if best.0 < 0.03 {
                break;
            }
            for i in 0..12 {
                let p = want + DVec2::from_angle(i as f64 * core::f64::consts::FRAC_PI_6) * ring as f64 * 0.6;
                let s = slope(p);
                if self.spot(p.x, p.y).green < -2.8 && s < best.0 {
                    best = (s, p);
                }
            }
        }
        best.1
    }

    pub fn facts(&self) -> HoleFacts {
        self.facts_from(0)
    }
    /// The hole from one of its tees: 0 at the back, 2 in front.
    pub fn facts_from(&self, tee: usize) -> HoleFacts {
        let at = self.land.tees[tee.min(2)].at;
        HoleFacts { par: self.hole.par, tee: DVec3::new(at.x, self.height(at.x, at.y), at.y), pin: self.pin }
    }
    pub fn length_from(&self, tee: usize) -> f64 {
        self.length() - self.land.axis.near(self.land.tees[tee.min(2)].at).along
    }
    /// Where the flags of the range stand, those of `Hole.targets` in their order. The flag of the hole itself is `pin`.
    pub fn flags(&self) -> Vec<DVec3> {
        self.hole.targets.iter().map(first_pin).map(|p| DVec3::new(p.x, self.height(p.x, p.y), p.y)).collect()
    }
    /// The range with another of its flags to play to: those of `Hole.targets` in their order, then its own.
    pub fn toward(&self, flag: usize) -> Self {
        let mut map = self.clone();
        let own = || self.land.green_at() + world(self.hole.green.pins[0]);
        map.pin = self.hole.targets.get(flag).map_or_else(own, first_pin);
        map
    }
    /// Where a flag can stand on one of the greens of the range, `at` so far from its middle to its edges, each -1 to 1.
    pub fn place_on(&self, green: usize, at: DVec2) -> DVec2 {
        let own = (self.land.green_at(), self.land.green_size());
        let (mid, size) = self.hole.targets.get(green).map_or(own, |g| (world(g.at), DVec2::new(g.size.0, g.size.1)));
        self.settle_pin(mid + at.clamp_length_max(1.0) * (size.min_element() - 3.0).max(0.0))
    }
    /// Where a flag can stand close to this place. None beside a green or at its very edge.
    pub fn flag_near(&self, at: DVec2) -> Option<DVec2> {
        if self.surface(at.x, at.y) != Surface::Green {
            return None;
        }
        // From the edge a little towards the middle.
        let ring =
            |r: usize| (0..16).map(move |i| at + DVec2::from_angle(i as f64 * core::f64::consts::TAU / 16.0) * r as f64 * 0.5);
        (0..=6).flat_map(ring).find(|p| self.spot(p.x, p.y).green < -1.2)
    }
    /// The place with this ground that is nearest to so far from the flag and so far round it, from straight before it.
    /// `back` is the way from the flag to the tee, `more` how much nearer or farther it may be.
    pub fn lie_near(&self, back: DVec2, far: f64, turn: f64, on: Surface, more: usize) -> Option<DVec2> {
        let aways = (0..=more * 2).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 } * i.div_ceil(2) as f64);
        aways.filter(|a| far + a > 1.0).find_map(|a| {
            let turns = (0..60).map(|i| turn + if i % 2 == 0 { 1.0 } else { -1.0 } * (i / 2) as f64 * 0.04);
            let mut all = turns.map(|t| self.pin + DVec2::from_angle(t).rotate(back) * (far + a));
            all.find(|p| self.surface(p.x, p.y) == on)
        })
    }
    /// The same ground with something else to aim at.
    pub fn aimed(&self, at: DVec2) -> Self {
        Self { pin: at, ..self.clone() }
    }
    /// The point of the hole a player faces first on a tee.
    pub fn first_look(&self, tee: usize) -> DVec2 {
        if self.hole.par == 3 {
            return self.pin;
        }
        self.land.axis.at((self.length() - self.length_from(tee) + 150.0).min(self.length()))
    }
    /// Length of the hole along the line of play, metres.
    pub fn length(&self) -> f64 {
        self.land.axis.length()
    }
    fn inside(&self, x: f64, z: f64) -> Option<(usize, usize, f64, f64)> {
        let (u, v) = ((x - self.origin.x) / CELL, (z - self.origin.y) / CELL);
        let ok = u >= 1.0 && v >= 1.0 && u < (self.cols - 3) as f64 && v < (self.rows - 3) as f64;
        let (i, j) = (u as usize, v as usize);
        ok.then_some((i, j, u - i as f64, v - j as f64))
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
        let view = s.off < 16.0
            && self.land.tees.iter().any(|t| {
                let (right, ahead) = t.seen(p);
                ahead > -6.0 && right.abs() < 7.0 + ahead.max(0.0) * 0.16
            });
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
            turn: r.range(0.0, core::f64::consts::TAU),
            variant: r.next_u64() as u32,
            off: 0.0,
        });
    }

    fn grow(&mut self, seed: u64) {
        let mut r = Rng::new(seed).fork(0x7EE5);
        let hole = self.hole.clone();
        let mut taken: BTreeMap<(i32, i32), Vec<(DVec2, f64)>> = BTreeMap::new();
        let cell = |p: DVec2| (libm::floor(p.x / 6.0) as i32, libm::floor(p.y / 6.0) as i32);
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
            let n = libm::round(a.distance(b) / row.gap.max(0.4)).max(1.0) as usize;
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
                    let a = r.range(0.0, core::f64::consts::TAU);
                    let q = DVec2::new(libm::cos(a), libm::sin(a)) * libm::sqrt(r.unit()) * DVec2::new(w.size.0, w.size.1);
                    let p = at + turn * q.x + turn.perp() * q.y;
                    if self.clear(p, b.crown * 0.7) && fits(p, room) {
                        self.plant(kind, p, &mut r);
                        break;
                    }
                }
            }
        }
    }

    /// Notes for each square of ground which plants a ball can meet there.
    fn sort_plants(&mut self) {
        for (i, p) in self.plants.iter().enumerate() {
            let b = p.kind.build();
            if b.leaves * b.crown < 0.6 && b.trunk == 0.0 {
                continue;
            }
            // As far as anything of it is seen.
            let reach = b.crown * p.scale + 0.8;
            let lo = (DVec2::new(p.pos.x, p.pos.z) - reach) / HASH_CELL;
            let hi = (DVec2::new(p.pos.x, p.pos.z) + reach) / HASH_CELL;
            for x in libm::floor(lo.x) as i32..=libm::floor(hi.x) as i32 {
                for z in libm::floor(lo.y) as i32..=libm::floor(hi.y) as i32 {
                    self.near.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
    }

    /// Past the rough, on whatever covers the country here.
    fn on_cover(&self, s: &Spot) -> bool {
        let c = self.hole.country.cover;
        c.kind != CoverKind::Grass && s.fairway as f64 > c.from && s.green > COVER_GREEN as f32 && s.tee > COVER_TEE as f32
    }

    /// Where a player may sensibly aim from the tee.
    pub fn tee_targets(&self) -> Vec<DVec2> {
        let mut out: Vec<DVec2> = Vec::new();
        if self.hole.par > 3 {
            let far = (self.length() - 40.0).min(280.0);
            out.extend((0..).map(|i| 120.0 + i as f64 * 20.0).take_while(|d| *d <= far).map(|d| self.land.axis.at(d)));
        }
        // The pin itself when it can be reached, over the corner too.
        out.extend(
            self.hole
                .green
                .pins
                .iter()
                .map(|p| self.land.green_at() + world(*p))
                .filter(|p| self.hole.par == 3 || p.length() < 290.0),
        );
        out.extend(self.land.targets.iter().map(|t| t.at));
        out
    }
    /// Somebody here could be hit from the tee, or would stand before the player's eyes.
    pub fn in_tee_lane(&self, p: DVec2) -> bool {
        // Level with the tee or ahead of it, close by: only well to the side.
        let near = self.land.tees.iter().enumerate().any(|(i, t)| {
            let (right, ahead) = t.seen(p);
            let room = if i == 0 { 14.0 + ahead * 0.7 } else { 11.0 + ahead * 0.5 };
            ahead > 0.5 && ahead < 60.0 && right.abs() < room
        });
        let targets = self.tee_targets();
        near || self.land.tees.iter().any(|b| targets.iter().any(|t| in_way(b.at, *t, p, 8.0, 0.13)))
    }
    /// Somebody here would stand between the fairway and the green.
    pub fn on_approach(&self, p: DVec2) -> bool {
        if self.hole.par == 3 {
            return false;
        }
        let pins = &self.hole.green.pins;
        [160.0, 120.0, 85.0, 55.0, 30.0].iter().any(|back| {
            let from = self.land.axis.at((self.length() - back).max(0.0));
            pins.iter().any(|t| in_way(from, self.land.green_at() + world(*t), p, 8.0, 0.06))
        })
    }

    /// Galleries stand in rows, on arcs around the tee or the green or along the fairway,
    /// always out of the line of play. Large ones have a rope in front.
    fn gather(&mut self, seed: u64) {
        let mut r = Rng::new(seed).fork(0xC20D);
        for (x, d, n) in self.hole.crowd.clone() {
            let start = world((x, d));
            let near = self.land.axis.near(start);
            let (tee, green) = (start.length() < 30.0, start.distance(self.land.green_at()) < 60.0);
            let focus = match (tee, green) {
                (true, _) => DVec2::ZERO,
                (_, true) => self.land.green_at(),
                _ => self.land.axis.at(near.along - 10.0),
            };
            let out = (start - focus).normalize_or(DVec2::Y);
            let base = libm::atan2(out.y, out.x);
            // Metres from one to the next, and from row to row: elbows need room.
            const BESIDE: f64 = 1.05;
            const BEHIND: f64 = 1.25;
            let row = libm::ceil(n as f64 / 2.4).clamp(4.0, 16.0);
            // Step back until the middle and both ends of the front row are clear.
            let mut radius = start.distance(focus);
            for _ in 0..24 {
                let ok = (-2..=2)
                    .filter(|i| self.stands(focus + DVec2::from_angle(base + *i as f64 * row * 0.2 / radius) * radius))
                    .count();
                if ok >= 4 {
                    break;
                }
                radius += 1.5;
            }
            let mut placed: Vec<DVec2> = Vec::new();
            for line in 0..6 {
                let far = radius + line as f64 * BEHIND;
                for i in 0..row as i32 {
                    if placed.len() >= n as usize {
                        break;
                    }
                    let step = i as f64 - (row - 1.0) * 0.5 + (line % 2) as f64 * 0.5;
                    let at = focus + DVec2::from_angle(base + step * BESIDE / radius) * far;
                    let q = at + DVec2::new(r.normal(), r.normal()) * 0.10;
                    // Gaps look natural.
                    if r.unit() < 0.10 || !self.stands(q) {
                        continue;
                    }
                    placed.push(q);
                    let look = if tee { focus } else { focus.lerp(self.land.axis.at((near.along - 25.0).max(0.0)), 0.3) } - q;
                    self.people.push(Person {
                        pos: DVec3::new(q.x, self.height(q.x, q.y), q.y),
                        turn: libm::atan2(look.x, -look.y) + r.normal() * 0.16,
                        seed: r.next_u64() as u32,
                    });
                }
            }
            if n >= 14 && placed.len() >= 8 {
                let half = row * 0.5 * BESIDE + 0.8;
                // Closer beside a tee, where the rope ends level with it.
                let posts = libm::round(half * 2.0 / if tee { 1.8 } else { 3.6 }).max(1.0);
                let mut rope: Vec<DVec3> = Vec::new();
                for i in 0..=posts as i32 {
                    let a = base + (i as f64 / posts * 2.0 - 1.0) * half / radius;
                    let [q, behind] = [1.1, 0.0].map(|near| focus + DVec2::from_angle(a) * (radius - near));
                    if self.takes_a_post(q) && !self.in_tee_lane(behind) {
                        rope.push(DVec3::new(q.x, self.height(q.x, q.y), q.y));
                    } else if rope.len() > 1 {
                        self.ropes.push(core::mem::take(&mut rope));
                    } else {
                        rope.clear();
                    }
                }
                if rope.len() > 1 {
                    self.ropes.push(rope);
                }
            }
        }
    }

    /// Whether a post of a rope may stand here: nearer to play than people, but not in anybody's way.
    fn takes_a_post(&self, q: DVec2) -> bool {
        let s = self.spot(q.x, q.y);
        let up = DVec3::new(q.x, self.height(q.x, q.y) + 0.6, q.y);
        s.fairway > 1.0
            && s.green > 3.0
            && s.bunker > 0.4
            && s.tee > 1.5
            && s.shore > 2.0
            && self.normal(q.x, q.y).y > 0.80
            && self.water(q.x, q.y).is_none()
            && self.post(up).is_none()
            && !self.on_approach(q)
    }

    /// Whether a spectator may stand here.
    pub fn stands(&self, q: DVec2) -> bool {
        let s = self.spot(q.x, q.y);
        let up = DVec3::new(q.x, self.height(q.x, q.y) + 0.6, q.y);
        s.fairway > 2.5
            && s.green > 4.5
            && s.bunker > 0.8
            && s.tee > 3.0
            && s.shore > 3.0
            && self.normal(q.x, q.y).y > 0.86
            && self.water(q.x, q.y).is_none()
            && self.post(up).is_none()
            && self.leaves(up) <= 0.0
            && !self.in_tee_lane(q)
            && !self.on_approach(q)
            && self.sites.iter().all(|(name, at, _, k)| {
                let room = if SMALL.contains(&name.as_str()) { 2.0 } else { 9.0 * k };
                DVec2::new(at.x, at.z).distance(q) > room
            })
    }

    /// Plants outside the playing grid, for the view only: groves with old trees inside and young
    /// ones and bushes along the edge, olives on terraces, and here and there a tree of its own.
    pub fn scenery(&self, reach: f64, step: f64, seed: u64) -> Vec<Plant> {
        if self.land.baked.is_some() {
            return self.gardens.clone();
        }
        self.wild_plants(reach, step, seed, |_| true)
    }

    /// The same, only where `keep` says so. The packing of a course needs it once.
    pub fn wild_plants(&self, reach: f64, step: f64, seed: u64, keep: impl Fn(DVec2) -> bool + Sync) -> Vec<Plant> {
        let mut r = Rng::new(seed).fork(0x5CE7);
        let mut out = self.gardens.clone();
        let mid = self.land.axis.at(self.length() * 0.5);
        // Bushes round the trunks beside the hole. A ball does not notice them.
        if self.land.terraced {
            for t in self.plants.iter().filter(|t| t.kind.is_tree() && t.scale > 0.6) {
                let at = DVec2::new(t.pos.x, t.pos.z);
                let much = if self.plants.len() > 600 { 0.25 } else { 0.7 };
                for _ in 0..2 {
                    let (on, way, far) = (r.unit(), r.range(0.0, core::f64::consts::TAU), r.range(0.7, 2.6));
                    let (variant, scale) = (r.next_u64() as u32, r.range(0.45, 1.05));
                    let p = at + DVec2::from_angle(way) * far;
                    let s = self.spot(p.x, p.y);
                    if on < much && keep(p) && s.from_mown() > 9.0 && s.bunker > 5.0 && s.path > 1.5 && s.shore > 4.0 {
                        let pos = DVec3::new(p.x, s.height as f64, p.y);
                        out.push(Plant { kind: Kind::Bush, pos, scale, turn: way, variant, off: s.off as f64 });
                    }
                }
            }
        }
        // Low scrub on the open slopes beside the hole.
        for i in 0..if self.land.terraced { self.cols * self.rows / 80 } else { 0 } {
            let (x, y, variant, b, turn) = (r.unit(), r.unit(), r.next_u64() as u32, r.unit(), i as f64);
            let p = self.origin + DVec2::new(x * (self.cols - 1) as f64, y * (self.rows - 1) as f64) * CELL;
            let (s, up) = (self.spot(p.x, p.y), self.normal(p.x, p.y).y);
            let w = self.land.wild(p, s.from_mown(), up);
            if s.from_mown() > 24.0
                && keep(p)
                && s.shore > 8.0
                && s.path > 2.5
                && up > 0.72
                && b > 1.05 - 0.75 * self.land.scrub(p) + 0.4 * w.wood - 0.35 * w.stone
            {
                let pos = DVec3::new(p.x, s.height as f64, p.y);
                out.push(Plant { kind: Kind::Bush, pos, scale: 0.35 + 0.1 * (i % 8) as f64, turn, variant, off: s.off as f64 });
            }
        }
        let n = (reach / step) as usize;
        let wide = n * 2 + 1;
        let luck: Vec<[f64; 7]> = (0..wide * wide).map(|_| core::array::from_fn(|_| r.unit())).collect();
        let grow = |i: usize, j: usize| {
            let [x, y, a, b, variant, size, turn] = luck[j * wide + i];
            let (variant, size, turn) = ((variant * 1e9) as u32, mix(0.82, 1.22, size), turn * core::f64::consts::TAU);
            let p = mid + (DVec2::new(i as f64, j as f64) - n as f64 + DVec2::new(x, y) - 0.5) * step;
            if p.distance(mid) > reach || (self.land.baked.is_none() && self.covers(p.x, p.y)) || !keep(p) {
                return None;
            }
            let guess = self.land.wild(p, 99.0, 0.97);
            if a > 0.45 * guess.wood + 0.26 {
                return None;
            }
            let s = self.land.spot(p);
            // Beside the holes of a property only what was planted there.
            if s.shore < 5.0 || s.height < 1.5 || (self.land.baked.is_some() && s.off < 100.0) {
                return None;
            }
            let near = |q: &(String, DVec3, f64, f64), room: f64| DVec2::new(q.1.x, q.1.z).distance(p) < room;
            if self.sites.iter().any(|q| !is_town(&q.0) && near(q, 14.0 * q.3.max(1.0)))
                || self.homes.iter().any(|q| near(q, if q.0 == "town_church" { 14.0 } else { 6.0 }))
            {
                return None;
            }
            // Nothing grows on cliffs.
            let round = [(0.0, 5.0), (4.33, -2.5), (-4.33, -2.5)].map(|(x, y)| {
                let q = DVec2::new(x, y);
                q * (self.land.spot(p + q).height - s.height) as f64
            });
            let fall = (round[0] + round[1] + round[2]).length() * 2.0 / 75.0;
            let drop = round.iter().map(|v| v.length() / 5.0).fold(0.0, f64::max);
            if fall > 1.08 || drop > 4.6 {
                return None;
            }
            let w = self.land.wild(p, s.from_mown(), 1.0 / libm::sqrt(1.0 + fall * fall));
            // Neighbours are of the same kind more often than not.
            let kin = (0.5 + noise(p / 75.0, seed + 68) * 0.9).clamp(0.0, 1.0);
            let kind = pick(&self.hole.scenery, mix(b, kin, 0.6));
            let (kind, scale) = if a < w.wood * w.wood * 0.45 {
                (kind, mix(0.55, 1.25, smooth(0.25, 1.0, w.wood)))
            } else if w.wood > 0.04 && a < 0.45 * w.wood + 0.06 {
                // The edge, and what grows between the trunks.
                (if b < 0.5 { kind } else { self.land.terraced.then_some(Kind::Bush) }, 0.36 + 0.5 * b)
            } else if w.terrace > 0.4 && a < 0.10 {
                (Some(Kind::Olive), 0.85)
            } else if a < 0.010 * smooth(-0.6, 0.2, self.hole.country.thick) + 0.002 {
                (kind, 1.2)
            } else if self.land.terraced && a < 0.24 * self.land.scrub(p) + 0.12 * w.stone && p.distance(mid) < 520.0 {
                // Scrub on open slopes, thicker among the rocks.
                (Some(Kind::Bush), 0.6 + 0.8 * b)
            } else {
                return None;
            };
            let kind = kind?;
            // Trunks go down to the ground on their lower side too.
            let pos = DVec3::new(p.x, s.height as f64 - if kind.is_tree() { fall * 0.35 } else { 0.0 }, p.y);
            Some(Plant { kind, pos, scale: scale * size, turn, variant, off: s.off as f64 })
        };
        let mut wood = vec![None; wide * wide];
        fill(&mut wood, wide, grow);
        out.extend(wood.into_iter().flatten());
        out
    }
}

/// Chooses by share, `at` from 0 to 1.
fn pick(mix: &[(Kind, f64)], at: f64) -> Option<Kind> {
    let mut left = at * mix.iter().map(|m| m.1).sum::<f64>();
    let found = mix.iter().find(|m| {
        left -= m.1;
        left < 0.0
    });
    found.or(mix.last()).map(|m| m.0)
}

/// Catmull-Rom weights.
fn cubic(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [0.5 * (-t + 2.0 * t2 - t3), 0.5 * (2.0 - 5.0 * t2 + 3.0 * t3), 0.5 * (t + 4.0 * t2 - 3.0 * t3), 0.5 * (-t2 + t3)]
}

impl HoleMap {
    /// The thickest of the crowns at `p`, taken `more` metres larger than they are. `full` tells what of
    /// one counts, by the way from its middle to the side and up.
    fn crowns(&self, p: DVec3, more: impl Fn(Kind) -> f64, full: impl Fn(f64, f64) -> bool) -> f64 {
        let key = (libm::floor(p.x / HASH_CELL) as i32, libm::floor(p.z / HASH_CELL) as i32);
        let Some(list) = self.near.get(&key) else { return 0.0 };
        let mut most = 0.0f64;
        for i in list {
            let t = &self.plants[*i as usize];
            let b = t.kind.build();
            let more = more(t.kind);
            let (top, base) = (b.height * t.scale + more, b.base * t.scale - more);
            let y = p.y - t.pos.y;
            if y < base || y > top {
                continue;
            }
            let v = (y - (top + base) * 0.5) / ((top - base) * 0.5);
            let r = DVec2::new(p.x - t.pos.x, p.z - t.pos.z).length() / (b.crown * t.scale + more);
            if full(r, v) {
                most = most.max(b.leaves);
            }
        }
        most
    }
    /// How high the trees over `p` reach, for whatever passes above them.
    pub fn treetop(&self, p: DVec2) -> Option<f64> {
        let key = (libm::floor(p.x / HASH_CELL) as i32, libm::floor(p.y / HASH_CELL) as i32);
        let over = self.near.get(&key)?.iter().filter_map(|i| {
            let t = &self.plants[*i as usize];
            let b = t.kind.build();
            let near = DVec2::new(t.pos.x, t.pos.z).distance(p) < b.crown * t.scale + 0.8;
            near.then_some(t.pos.y + b.height * t.scale)
        });
        over.reduce(f64::max)
    }
    /// Leaves at `p` or right beside it, as a camera sees them: to the outermost twigs. Bushes are drawn a good
    /// deal wider and higher than what of them stops a ball.
    pub fn twigs(&self, p: DVec3) -> f64 {
        let more = |k: Kind| if k.build().bushy() { 0.8 } else { 0.25 };
        self.crowns(p, more, |r, v| r * r * r * r + v * v * v * v < 1.0)
    }
}

impl Ground for HoleMap {
    fn height(&self, x: f64, z: f64) -> f64 {
        if let Some(b) = &self.land.baked {
            return b.height(DVec2::new(x, z));
        }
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
            _ if self.normal(x, z).y < 0.74 || s.beach < -0.5 => Surface::Rock,
            _ if s.beach > 0.5 && s.shore < 15.0 => Surface::Beach,
            _ if s.fairway < FIRST_CUT as f32 => Surface::FirstCut,
            _ if self.on_cover(&s) => match self.hole.country.cover.kind {
                CoverKind::Grass | CoverKind::Heather | CoverKind::Moss => Surface::DeepRough,
                CoverKind::Sand | CoverKind::Needles => Surface::Waste,
                CoverKind::Leaves => Surface::Rough,
                CoverKind::Lava => Surface::Rock,
            },
            _ if (s.fairway as f64) < LIGHT_ROUGH || s.green < 16.0 => Surface::Rough,
            _ => Surface::DeepRough,
        }
    }
    fn water(&self, x: f64, z: f64) -> Option<f64> {
        let h = self.height(x, z);
        if h < 0.0 && self.land.has_sea() {
            return Some(0.0);
        }
        self.land.pond(DVec2::new(x, z), h)
    }
    fn out_of_bounds(&self, x: f64, z: f64) -> bool {
        let beside = || self.spot(x, z).off as f64 > self.hole.place.as_ref().map_or(BOUNDS, |p| p.beside);
        self.land.baked.as_ref().and_then(|b| b.beyond(DVec2::new(x, z))).unwrap_or_else(beside) && self.water(x, z).is_none()
    }
    fn leaves(&self, p: DVec3) -> f64 {
        self.crowns(p, |_| 0.0, |r, v| r * r + v * v < 0.86)
    }
    fn thicket(&self, p: DVec3) -> bool {
        // A hand's width of twigs around what stops a ball.
        self.crowns(p, |k| if k.build().bushy() { 0.2 } else { f64::NEG_INFINITY }, |r, v| r * r + v * v < 1.0) > 0.0
    }
    fn post(&self, p: DVec3) -> Option<Post> {
        let key = (libm::floor(p.x / HASH_CELL) as i32, libm::floor(p.z / HASH_CELL) as i32);
        let at = DVec2::new(p.x, p.z);
        self.near.get(&key)?.iter().find_map(|i| {
            let t = &self.plants[*i as usize];
            let b = t.kind.build();
            let centre = DVec2::new(t.pos.x, t.pos.z);
            let (radius, top) = (b.trunk * t.scale + 0.02, t.pos.y + b.height * 0.75 * t.scale);
            (b.trunk > 0.0 && p.y < top && centre.distance_squared(at) < radius * radius).then_some(Post { centre, radius, top })
        })
    }
    fn wall(&self, from: DVec3, to: DVec3) -> Option<Wall> {
        let all = self.solids.iter().filter_map(|s| s.meets(from, to));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|w| w.1)
    }
}
