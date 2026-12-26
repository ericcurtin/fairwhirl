// SPDX-License-Identifier: Apache-2.0
//! Builds the land of a hole. The same baked fields feed the ball physics and
//! the picture, so what you see is what the ball hits.

use crate::{
    course::{Country, CoverKind, Hole, Kind, Site},
    shape::{Line, chaikin, fbm, mix, noise, outline, smin, smooth, sq},
    solids::Solid,
};
use alloc::{collections::BTreeMap, string::String, vec, vec::Vec};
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
    /// 1 on a beach, 0 on a cliff.
    pub beach: f32,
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
    beaches: Vec<(DVec2, f64)>,
    hills: Vec<(DVec2, f64, f64)>,
    mesas: Vec<(DVec2, f64, f64)>,
    cones: Vec<(DVec2, f64, f64)>,
    bunkers: Vec<Dip>,
    green: GreenShape,
    /// Back, middle and front. Holes with no room for a shorter one repeat the one behind it.
    tees: Vec<TeeBox>,
    /// Level ground under big buildings, and how wide its banks are.
    pads: Vec<(TeeBox, f64)>,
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
fn crags(p: DVec2, seed: u64) -> f64 {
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
        knots.push((green_at, 0.0));
        let axis = Line::new(&knots);
        let rise = (0..=(axis.length() / 9.0) as usize)
            .map(|i| i as f64 * 9.0)
            .map(|a| (axis.at(a), along_rise(&hole.rise, a)))
            .collect();
        let outline = |p: &Vec<(f64, f64)>| chaikin(&p.iter().map(|q| world(*q)).collect::<Vec<_>>(), 3);
        let places = |v: &[(f64, f64, f64, f64)]| v.iter().map(|h| (world((h.0, h.1)), h.2, h.3)).collect::<Vec<_>>();
        let g = &hole.green;
        let fall = g.tilt.1.to_radians();
        let mut land = Self {
            seed,
            country: hole.country,
            fairway,
            axis,
            rise,
            path: Line::new(&hole.path.iter().map(|p| (world(*p), 1.3)).collect::<Vec<_>>()),
            sea: hole.sea.iter().map(outline).collect(),
            ponds: hole.ponds.iter().map(|p| (outline(&p.edge), p.level)).collect(),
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
            tees: Vec::new(),
            pads: Vec::new(),
        };
        // Hills lift the whole hole, so a pond rises with its lowest bank.
        for i in 0..land.ponds.len() {
            let low = land.ponds[i].0.iter().map(|p| land.base(*p, 0.1)).fold(f64::MAX, f64::min);
            land.ponds[i].1 = land.ponds[i].1.max(low - 0.9);
        }
        land.green.height = land.base(green_at, 0.2) + g.lift;
        let back = TeeBox {
            at: DVec2::ZERO,
            ahead: DVec2::NEG_Y,
            half: DVec2::new(4.6, 6.5),
            height: land.base(DVec2::ZERO, 0.0) + 0.5,
        };
        land.tees = vec![back];
        for shares in if hole.par == 3 { [(0.09, 0.22), (0.23, 0.40)] } else { [(0.07, 0.15), (0.17, 0.27)] } {
            let next = land.room_for_tee(shares).unwrap_or(land.tees[land.tees.len() - 1]);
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
        land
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
        !self.sea.is_empty()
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

    pub fn spot(&self, p: DVec2) -> Spot {
        let f = self.fairway.near(p);
        let axis = self.axis.near(p);
        let fairway = f.distance - f.value + noise(p / 13.0, self.seed + 3) * 1.2 + noise(p / 41.0, self.seed + 4) * 3.2;
        let green = self.green.distance(p);
        let tee = self.tees.iter().map(|t| t.distance(p)).fold(f64::MAX, f64::min);
        let near = fairway.min(green - 6.0).min(tee - 3.0);
        let wild = smooth(6.0, 70.0, near);
        let mut h = self.base(p, wild);
        // Gentle banks frame the hole.
        h += 1.3 * smooth(4.0, 26.0, near);

        for (b, bank) in &self.pads {
            let t = 1.0 - smooth(0.0, *bank, b.distance(p));
            if t > 0.0 {
                h = mix(h, b.height, t * smooth(2.0, 12.0, near));
            }
        }

        let g = 1.0 - smooth(0.6, 11.0 + self.green.lift.abs() * 3.5, green);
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
    /// Posts with a rope between them, in front of large galleries.
    pub ropes: Vec<Vec<DVec3>>,
    pub sites: Vec<(String, DVec3, f64, f64)>,
    /// Those of them that a ball cannot pass.
    pub solids: Vec<Solid>,
    pub pin: DVec2,
    near: BTreeMap<(i32, i32), Vec<u32>>,
}

const HASH_CELL: f64 = 8.0;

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
fn fill<T: Send>(grid: &mut [T], cols: usize, at: impl Fn(usize, usize) -> T + Sync) {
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
        let tiles = |v: f64| libm::ceil(v / CELL / TILE as f64) as usize * TILE + 1;
        let (cols, rows) = (tiles(hi.x - origin.x), tiles(hi.y - origin.y));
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
        map.solids = map.sites.iter().filter_map(|(name, at, turn, k)| Solid::new(name, *at, *turn, *k)).collect();
        map.pin = map.settle_pin(pin);
        map.grow(seed);
        map.gather(seed);
        map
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
                    (r.unit(), r.unit(), r.next_u64() as u32, r.range(0.8, 1.35), r.range(0.0, core::f64::consts::TAU));
                if p.distance(mid) > reach || self.covers(p.x, p.y) {
                    continue;
                }
                let thick = fbm(p / 130.0, 3, seed + 44) + self.hole.country.thick;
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
                // Nothing grows on cliffs.
                let up = self.land.spot(p + DVec2::X * 6.0).height - s.height;
                let across = self.land.spot(p + DVec2::Y * 6.0).height - s.height;
                if libm::hypotf(up, across) > 6.5 {
                    continue;
                }
                let Some(kind) = pick(&self.hole.scenery, b) else { continue };
                out.push(Plant { kind, pos: DVec3::new(p.x, s.height as f64, p.y), scale, turn, variant, off: s.off as f64 });
            }
        }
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
    /// Leaves at `p` or right beside it, as a camera sees them: to the outermost twigs. Bushes are drawn a good
    /// deal wider and higher than what of them stops a ball.
    pub fn twigs(&self, p: DVec3) -> f64 {
        let more = |k: Kind| if k.build().bushy() { 0.8 } else { 0.25 };
        self.crowns(p, more, |r, v| r * r * r * r + v * v * v * v < 1.0)
    }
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
        let p = DVec2::new(x, z);
        self.land.ponds.iter().find(|(edge, level)| h < *level && outline(edge, p) < 4.0).map(|(_, level)| *level)
    }
    fn out_of_bounds(&self, x: f64, z: f64) -> bool {
        self.spot(x, z).off as f64 > BOUNDS && self.water(x, z).is_none()
    }
    fn leaves(&self, p: DVec3) -> f64 {
        self.crowns(p, |_| 0.0, |r, v| r * r + v * v < 0.86)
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
