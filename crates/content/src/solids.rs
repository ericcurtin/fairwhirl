// SPDX-License-Identifier: Apache-2.0
//! Buildings, walls and rocks as boxes that a ball cannot pass.

use alloc::{collections::BTreeMap, string::String, sync::Arc, vec::Vec};
use core::f64::consts::FRAC_PI_4;
use fairwhirl_core::{flight::RADIUS, ground::Wall};
use glam::{DVec2, DVec3};

/// Set pieces that float, hang in the air or are of cloth, and the villages, which are far out of
/// bounds. A ball goes past them.
pub const GIVES_WAY: [&str; 8] =
    ["balloon", "fishing_boat", "parasol", "sailboat_a", "sailboat_b", "village_a", "village_b", "yacht"];

/// Lowest and highest corner of a box, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub lo: DVec3,
    pub hi: DVec3,
}

type Yard = BTreeMap<String, Arc<[Block]>>;

fn read() -> Yard {
    type Row = (i32, i32, i32, i32, i32, i32);
    let all: BTreeMap<String, Vec<Row>> = ron::from_str(include_str!("../data/solids.ron")).unwrap_or_default();
    let metres = |x, y, z| DVec3::new(f64::from(x), f64::from(y), f64::from(z)) / 100.0;
    let block = |r: &Row| Block { lo: metres(r.0, r.1, r.2), hi: metres(r.3, r.4, r.5) };
    all.into_iter().map(|(name, rows)| (name, rows.iter().map(block).collect())).collect()
}

/// The boxes of a set piece, none for what gives way.
#[cfg(feature = "std")]
fn blocks(name: &str) -> Option<Arc<[Block]>> {
    static ALL: std::sync::OnceLock<Yard> = std::sync::OnceLock::new();
    ALL.get_or_init(read).get(name).cloned()
}
#[cfg(not(feature = "std"))]
fn blocks(name: &str) -> Option<Arc<[Block]>> {
    read().get(name).cloned()
}

/// A set piece where it stands.
#[derive(Clone, Debug)]
pub struct Solid {
    pub name: String,
    pub at: DVec3,
    pub blocks: Arc<[Block]>,
    /// Sine and cosine of its turn in the world.
    turn: (f64, f64),
    scale: f64,
    /// No part of it is further from `at`, level and in all.
    pub reach: f64,
}

impl Solid {
    /// `turn` in radians as courses write it.
    pub fn new(name: &str, at: DVec3, turn: f64, scale: f64) -> Option<Self> {
        let blocks = blocks(name)?;
        // Models face +z, headings are measured from -z.
        let a = core::f64::consts::PI - turn;
        let far = |b: &Block| b.lo.abs().max(b.hi.abs()).length();
        let reach = blocks.iter().map(far).fold(0.0, f64::max) * scale + 0.1;
        Some(Self { name: name.into(), at, blocks, turn: (libm::sin(a), libm::cos(a)), scale, reach })
    }

    fn inward(&self, d: DVec3) -> DVec3 {
        let (s, c) = self.turn;
        DVec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
    }
    fn outward(&self, d: DVec3) -> DVec3 {
        let (s, c) = self.turn;
        DVec3::new(d.x * c + d.z * s, d.y, d.z * c - d.x * s)
    }
    /// A point of the model in the world.
    pub fn place(&self, p: DVec3) -> DVec3 {
        self.at + self.outward(p * self.scale)
    }
    /// A point of the world in the model.
    pub fn find(&self, p: DVec3) -> DVec3 {
        self.inward(p - self.at) / self.scale
    }

    /// The first side that a ball meets between two points. A ball that is inside may leave.
    pub fn meets(&self, from: DVec3, to: DVec3) -> Option<(f64, Wall)> {
        let (a, b) = (DVec2::new(from.x, from.z), DVec2::new(to.x, to.z));
        let at = DVec2::new(self.at.x, self.at.z);
        let step = a.distance(b);
        if a.distance_squared(at) > (self.reach + step) * (self.reach + step) {
            return None;
        }
        let (from, to) = (self.find(from), self.find(to));
        let way = to - from;
        let r = RADIUS / self.scale;
        let mut first: Option<(f64, usize, f64)> = None;
        for b in self.blocks.iter() {
            // Points are the lowest of the ball.
            let (lo, hi) = (b.lo - DVec3::new(r, 2.0 * r, r), b.hi + DVec3::new(r, 0.0, r));
            let (mut enter, mut leave, mut side) = (-1.0, 1.0, (0, 0.0));
            for k in 0..3 {
                if way[k].abs() < 1e-12 {
                    if from[k] <= lo[k] || from[k] >= hi[k] {
                        leave = -2.0;
                    }
                    continue;
                }
                let (near, far) = if way[k] > 0.0 { (lo[k], hi[k]) } else { (hi[k], lo[k]) };
                let t = (near - from[k]) / way[k];
                if t > enter {
                    (enter, side) = (t, (k, -way[k].signum()));
                }
                leave = f64::min(leave, (far - from[k]) / way[k]);
            }
            if enter >= 0.0 && enter < leave && first.is_none_or(|f| enter < f.0) {
                first = Some((enter, side.0, side.1));
            }
        }
        let (t, axis, sign) = first?;
        let mut normal = DVec3::ZERO;
        normal[axis] = sign;
        let at = from + way * t + normal * 1e-4;
        // Away from the middle where there is no way.
        let off = if normal.y > 0.5 { self.off(at) } else { None };
        let way = self.outward(off.unwrap_or(DVec3::new(at.x, 0.0, at.z).normalize_or(DVec3::X)));
        Some((t, Wall { at: self.place(at), normal: self.outward(normal), off: DVec2::new(way.x, way.z) }))
    }

    /// The short way over an edge from the top of a box, straight or slanting, or round one corner.
    fn off(&self, at: DVec3) -> Option<DVec3> {
        let r = RADIUS / self.scale;
        // Only what stands as high as the ball or just below it matters.
        let near: Vec<&Block> = self.blocks.iter().filter(|b| b.hi.y > at.y - 0.05 && b.lo.y < at.y + 2.0 * r).collect();
        // How far it is that way to an edge, or else to a wall.
        let edge = |at: DVec3, way: DVec3| {
            // From where to where the ball is over a box.
            let over = |b: &&Block| {
                let (mut from, mut to) = (0.0, f64::MAX);
                for k in [0, 2] {
                    let (lo, hi) = (b.lo[k] - r - at[k], b.hi[k] + r - at[k]);
                    if way[k].abs() < 1e-9 {
                        to = if lo < 0.0 && hi > 0.0 { to } else { -1.0 };
                    } else {
                        from = f64::max(from, f64::min(lo / way[k], hi / way[k]));
                        to = f64::min(to, f64::max(lo / way[k], hi / way[k]));
                    }
                }
                (from < to).then_some((from, to, b.hi.y > at.y + 0.005))
            };
            let mut all: Vec<_> = near.iter().filter_map(over).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut end = 0.0;
            for (from, to, high) in all {
                if from > end + 1e-3 {
                    break;
                }
                if high {
                    return Err(from);
                }
                end = f64::max(end, to);
            }
            Ok(end)
        };
        let turn = |i: i32| DVec3::new(libm::cos(f64::from(i) * FRAC_PI_4), 0.0, libm::sin(f64::from(i) * FRAC_PI_4));
        let ways = || (0..8).map(turn);
        let straight = |at: DVec3| {
            let all = ways().filter_map(|w| Some((edge(at, w).ok()?, w)));
            all.min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let bent = || {
            let legs = ways().filter_map(|w| Some((w, edge(at, w).err()?)));
            let stops =
                legs.flat_map(|(w, wall)| (1..).map(|i| f64::from(i) * 0.2).take_while(move |d| *d < wall).map(move |d| (d, w)));
            stops.filter_map(|(d, w)| Some((d + straight(at + w * d)?.0, w))).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        straight(at).or_else(bent).map(|w| w.1)
    }
}
