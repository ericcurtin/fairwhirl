// SPDX-License-Identifier: Apache-2.0
//! The country round the holes of a property: one coast that joins theirs, mountains and islands.

use fairwhirl_content::{
    shape::{fbm, mix, noise, outline, smin, smooth, sq},
    terrain::crags,
};
use fairwhirl_course::contour::rings;
use glam::DVec2;
use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct Sketch {
    /// Outline of the mainland, roughly.
    pub mainland: Vec<[f64; 2]>,
    #[serde(rename = "island")]
    pub islands: Vec<Rise>,
    #[serde(rename = "hill")]
    pub hills: Vec<Rise>,
    /// Lines along which there is surely land, or surely sea.
    #[serde(rename = "stroke")]
    pub strokes: Vec<Stroke>,
    /// East, north, radius.
    pub beaches: Vec<[f64; 3]>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct Rise {
    at: [f64; 2],
    /// Half sizes to the east and to the north.
    size: [f64; 2],
    high: f64,
    /// Turned to the left, degrees.
    #[serde(default)]
    turn: f64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    land: bool,
    line: Vec<[f64; 2]>,
    wide: f64,
}

/// What a hole says about a place.
#[derive(Clone, Copy, Default)]
pub struct Claim {
    /// Metres from the line of play.
    pub off: f64,
    pub shore: f64,
    pub height: f64,
    pub beach: f64,
    /// The hole lies by the sea.
    pub sea: bool,
}

/// Metres from the middle to the edge of the grid on which coasts are joined, and its step.
const HALF: f64 = 1424.0;
const STEP: f64 = 8.0;
/// Finer steps for the distance to the coast.
const FINE: f64 = 4.0;
/// Distances to the coast are worked out this far.
const REACH: f64 = 140.0;
const SEED: u64 = 771;

struct Field {
    n: usize,
    step: f64,
    v: Vec<f64>,
}

impl Field {
    fn at(&self, p: DVec2) -> f64 {
        let q = ((p + HALF) / self.step).clamp(DVec2::ZERO, DVec2::splat((self.n - 1) as f64 - 1e-6));
        let (i, j, f) = (q.x as usize, q.y as usize, q - q.floor());
        let row = |j: usize| mix(self.v[j * self.n + i], self.v[j * self.n + i + 1], f.x);
        mix(row(j), row(j + 1), f.y)
    }
}

pub struct Country {
    sketch: Sketch,
    mainland: Vec<DVec2>,
    shore: Field,
    base: Field,
    beach: Field,
}

pub fn line_distance(l: &[[f64; 2]], p: DVec2) -> f64 {
    let one = |a: DVec2, b: DVec2| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t))
    };
    if l.len() < 2 {
        return l.first().map_or(1e9, |a| p.distance(DVec2::from(*a)));
    }
    l.windows(2).map(|w| one(w[0].into(), w[1].into())).fold(1e9, f64::min)
}

fn wander(p: DVec2, by: f64, size: f64, seed: u64) -> DVec2 {
    p + DVec2::new(fbm(p / size, 3, seed), fbm(p / size, 3, seed + 50)) * by
}

impl Rise {
    /// 0 in the middle, 1 at the edge, with a bent outline.
    fn away(&self, p: DVec2, seed: u64) -> f64 {
        let small = self.size[0].min(self.size[1]);
        let q = wander(p, small * 0.55, small * 1.1, seed) - DVec2::from(self.at);
        let a = DVec2::from_angle(self.turn.to_radians());
        (DVec2::new(q.dot(a), a.perp_dot(q)) / DVec2::from(self.size)).length()
    }
    /// Ridges with shoulders and gullies between them, about 0.2 to 1.2.
    fn relief(&self, p: DVec2, seed: u64) -> f64 {
        let s = self.size[0].min(self.size[1]) * 0.95;
        let q = wander(p, s * 0.25, s * 0.6, seed + 7);
        // Large ones have more than one top and sharper ridges, small ones are for houses and trees.
        let large = smooth(140.0, 330.0, s);
        let tops = 0.24 * large * fbm(q / (s * 0.8), 2, seed + 41);
        let up = mix(0.62, 0.47, large)
            + tops
            + mix(0.34, 0.44, large) * crags(q / s, seed + 11)
            + mix(0.09, 0.17, large) * crags(q / (s * 0.36).min(150.0), seed + 23);
        // Broad shoulders at the top, never a cone.
        up - 0.55 * (up - 0.86).max(0.0)
    }
}

impl Country {
    /// `ask` gives what the nearest holes say about a place, with shares that make 1.
    pub fn new(sketch: Sketch, ask: impl Fn(DVec2) -> Vec<(f64, Claim)> + Sync) -> Self {
        let mut c = Self {
            mainland: fairwhirl_content::shape::chaikin(&sketch.mainland.iter().map(|p| DVec2::from(*p)).collect::<Vec<_>>(), 2),
            sketch,
            shore: Field { n: 0, step: FINE, v: vec![] },
            base: Field { n: 0, step: STEP, v: vec![] },
            beach: Field { n: 0, step: STEP, v: vec![] },
        };
        let n = (2.0 * HALF / STEP) as usize + 1;
        let place = |k: usize| DVec2::new((k % n) as f64, (k / n) as f64) * STEP - HALF;
        let said: Vec<Vec<(f64, Claim)>> = parallel(n * n, |k| ask(place(k)));
        let near = |k: usize| said[k].iter().map(|c| c.1.off).fold(999.0, f64::min);
        // The coast: fixed near the holes, free further out, held by the sketch far away.
        let coast: Vec<(f64, f64)> = parallel(n * n, |k| {
            let (p, t) = (place(k), near(k));
            let (mut sum, mut pull) = (0.0, 0.0);
            for (share, c) in &said[k] {
                let reach = if c.shore < 0.0 {
                    330.0
                } else if c.sea {
                    150.0
                } else {
                    120.0
                };
                let w = if t < 78.0 { 1e4 * share } else { 0.5 * share * sq(1.0 - smooth(78.0, reach, c.off)) };
                (sum, pull) = (sum + w * c.shore.clamp(-120.0, 120.0), pull + w);
            }
            let w = 0.05 * smooth(150.0, 300.0, t) + 0.002 * smooth(90.0, 150.0, t);
            (sum, pull) = (sum + w * c.far_shore(p).clamp(-120.0, 120.0), pull + w);
            for s in &c.sketch.strokes {
                let inside = s.wide * 0.5 - line_distance(&s.line, p);
                let w = if t < 60.0 { 0.0 } else { 0.8 * smooth(-10.0, 25.0, inside) };
                (sum, pull) = (sum + w * inside.max(12.0) * if s.land { 1.0 } else { -1.0 }, pull + w);
            }
            (sum, pull)
        });
        let mut v = settle(n, &coast, 900);
        for (k, v) in v.iter_mut().enumerate() {
            let (p, free) = (place(k), smooth(74.0, 160.0, near(k)));
            // Coves and points where no hole has a say.
            *v += free * (fbm(p / 120.0, 3, SEED) * 34.0 + fbm(p / 34.0, 3, SEED + 3) * 13.0);
        }
        c.shore = distances(n, &v);
        let land: Vec<(f64, f64)> = parallel(n * n, |k| {
            let (p, t) = (place(k), near(k));
            let (mut sum, mut pull) = (0.0, 0.0);
            for (share, c) in said[k].iter().filter(|c| c.1.shore > 14.0 && t < 60.0) {
                (sum, pull) = (sum + 1e3 * share * c.height, pull + 1e3 * share);
            }
            let w = 0.001 + 0.03 * smooth(120.0, 300.0, t);
            (sum + w * (17.0 + 8.0 * fbm(p / 240.0, 2, SEED + 9)), pull + w)
        });
        c.base = Field { n, step: STEP, v: settle(n, &land, 900) };
        let sand: Vec<(f64, f64)> = parallel(n * n, |k| {
            let (p, t) = (place(k), near(k));
            let (mut sum, mut pull) = (0.0, 0.0);
            for (share, c) in said[k].iter().filter(|_| t < 78.0) {
                (sum, pull) = (sum + 1e3 * share * c.beach, pull + 1e3 * share);
            }
            let drawn = c.sketch.beaches.iter().map(|b| 1.0 - smooth(b[2] * 0.6, b[2], p.distance(DVec2::new(b[0], b[1]))));
            let w = 0.02 + 0.3 * smooth(78.0, 130.0, t);
            (sum + w * drawn.fold(0.0, f64::max), pull + w)
        });
        c.beach = Field { n, step: STEP, v: settle(n, &sand, 400) };
        c
    }

    /// Metres inland on the mainland and the islands, less than 0 at sea.
    fn far_shore(&self, p: DVec2) -> f64 {
        let q = wander(p, 90.0, 420.0, SEED + 60);
        let main = -outline(&self.mainland, q) + fbm(p / 70.0, 3, SEED + 61) * 26.0;
        let isle = |(i, r): (usize, &Rise)| {
            let small = r.size[0].min(r.size[1]);
            (1.0 - r.away(p, SEED + 100 + i as u64 * 17)) * small + fbm(p / 60.0, 3, SEED + 62) * 20.0
        };
        self.sketch.islands.iter().enumerate().map(isle).fold(main, f64::max)
    }

    fn mountains(&self, p: DVec2) -> f64 {
        let hill = |(i, r): (usize, &Rise)| {
            let seed = SEED + 300 + i as u64 * 41;
            let d = r.away(p, seed);
            if d > 2.4 { 0.0 } else { r.high * (-1.3 * d * d).exp() * r.relief(p, seed) }
        };
        let isle = |(i, r): (usize, &Rise)| {
            let d = r.away(p, SEED + 100 + i as u64 * 17);
            let up = (-1.7 * d * d).exp() * (1.0 - smooth(0.5, 1.25, d));
            if up > 0.0 { r.high * up * r.relief(p, SEED + 500 + i as u64 * 29) } else { 0.0 }
        };
        self.sketch.hills.iter().enumerate().map(hill).sum::<f64>()
            + self.sketch.islands.iter().enumerate().map(isle).fold(0.0, f64::max)
    }

    /// `off` is how far the nearest line of play is.
    pub fn height(&self, p: DVec2, off: f64) -> f64 {
        let edge = HALF - p.abs().max_element();
        let near = smooth(20.0, 150.0, edge);
        let far = if near < 1.0 { self.far_shore(p) } else { 0.0 };
        let c = if near > 0.0 { mix(far, self.shore.at(p), near) } else { far };
        let base = if near > 0.0 { mix(17.0, self.base.at(p), near) } else { 17.0 };
        let mut h =
            base + fbm(p / 95.0, 4, SEED + 5) * 9.0 * smooth(60.0, 140.0, off) + self.mountains(p) * smooth(45.0, 150.0, off);
        // The land keeps above the water until it meets the coast.
        h = h.max(2.5 + (c * 0.06).clamp(0.0, 6.0));
        let steep = 1.0 + 0.9 * noise(p / 130.0, SEED + 15);
        let wide = 7.0 * steep.max(0.5) + (0.16 + 0.20 * steep.max(0.0)) * h;
        let cliff = mix(-7.0 + (c * 0.12).clamp(-20.0, 0.0), h, smooth(-0.5, wide, c));
        let sand = if c < 0.0 { c * 0.11 } else { c * 0.075 + sq((c - 9.0).max(0.0) / 9.0) };
        let beach = if near > 0.0 { self.beach.at(p) * near } else { 0.0 };
        mix(cliff, smin(h, sand - 0.15, 1.5), beach)
    }
}

fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(10);
    let f = &f;
    let part = |j: usize| move || (n * j / jobs..n * (j + 1) / jobs).map(f).collect::<Vec<T>>();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..jobs).map(|j| s.spawn(part(j))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    })
}

/// The smoothest numbers that follow what pulls on them: (pull times value, pull) for each point.
fn settle(n: usize, pull: &[(f64, f64)], rounds: usize) -> Vec<f64> {
    let mut v: Vec<f64> = pull.iter().map(|p| if p.1 > 0.0 { p.0 / p.1 } else { 0.0 }).collect();
    for round in 0..rounds * 2 {
        // Every other point, then the rest, a little too far each time.
        for j in 0..n {
            for i in ((j + round) % 2..n).step_by(2) {
                let k = j * n + i;
                let around =
                    [(i > 0).then(|| k - 1), (i + 1 < n).then_some(k + 1), (j > 0).then(|| k - n), (j + 1 < n).then_some(k + n)];
                let (s, m) = around.iter().flatten().fold((0.0, 0.0), |(s, m), q| (s + v[*q], m + 1.0));
                let want = (s / m + pull[k].0) / (1.0 + pull[k].1);
                v[k] += (want - v[k]) * 1.8;
            }
        }
    }
    v
}

/// Metres to the line where a field crosses nothing, with its sign.
fn distances(n: usize, v: &[f64]) -> Field {
    let m = (2.0 * HALF / FINE) as usize + 1;
    let field = Field { n, step: STEP, v: v.to_vec() };
    let mut out = vec![REACH; m * m];
    for r in rings(n, n, |i, j| -v[j * n + i]) {
        for i in 0..r.len() {
            let (a, b) = (r[i] * STEP, r[(i + 1) % r.len()] * STEP);
            // Edges of the grid are no coast.
            let rim = |p: DVec2| p.min_element() < STEP * 0.5 || p.max_element() > 2.0 * HALF - STEP * 0.5;
            if rim(a) && rim(b) {
                continue;
            }
            let (low, high) = ((a.min(b) - REACH) / FINE, (a.max(b) + REACH) / FINE);
            for y in low.y.max(0.0) as usize..=(high.y.max(0.0) as usize).min(m - 1) {
                for x in low.x.max(0.0) as usize..=(high.x.max(0.0) as usize).min(m - 1) {
                    let p = DVec2::new(x as f64, y as f64) * FINE;
                    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                    let d = &mut out[y * m + x];
                    *d = d.min(p.distance(a.lerp(b, t)));
                }
            }
        }
    }
    for (k, d) in out.iter_mut().enumerate() {
        let p = DVec2::new((k % m) as f64, (k / m) as f64) * FINE - HALF;
        *d *= if field.at(p) < 0.0 { -1.0 } else { 1.0 };
    }
    Field { n: m, step: FINE, v: out }
}
