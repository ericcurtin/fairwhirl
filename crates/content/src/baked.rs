// SPDX-License-Identifier: Apache-2.0
//! The land round one hole of a packed course. The hole keeps its own frame, only here it is
//! turned into that of the property: metres east and north of its middle.

use crate::{
    course::{Hole, Place},
    pack::{Field, Grid, Outline, Pack},
    shape::{mix, smooth, sq},
};
use alloc::{sync::Arc, vec, vec::Vec};
use glam::DVec2;

/// Distances to outlines are exact up to this far, metres.
const NEAR: f64 = 48.0;
const CELL: f64 = 8.0;
/// Height of a strip in which edges are looked for that a line to the west crosses.
const STRIP: f64 = 2.0;
/// Land unpacked in full round the grid of a hole, so that both meet at its edge.
const MARGIN: f64 = 40.0;

/// All edges of one kind, sorted by place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Edges {
    low: DVec2,
    cols: usize,
    rows: usize,
    edges: Vec<(DVec2, DVec2)>,
    cells: Vec<Vec<u32>>,
    strips: Vec<Vec<u32>>,
    /// For every cell how many rings of cells away the nearest edge is, and `INSIDE` where all of it is inside.
    rings: Vec<u8>,
}

/// Cells to look at round a place, and one more as an edge may lie at their far side.
const RINGS: u8 = (NEAR / CELL) as u8 + 1;
const INSIDE: u8 = 128;

impl Edges {
    fn new<'a>(rings: impl Iterator<Item = &'a Vec<DVec2>>, low: DVec2, high: DVec2) -> Self {
        let size = ((high - low) / CELL).ceil();
        let (cols, rows) = (size.x.max(1.0) as usize, size.y.max(1.0) as usize);
        let strips = libm::ceil((high.y - low.y) / STRIP).max(1.0) as usize;
        let mut e = Self {
            low,
            cols,
            rows,
            edges: vec![],
            cells: vec![vec![]; cols * rows],
            strips: vec![vec![]; strips],
            rings: vec![],
        };
        for r in rings {
            let (l, h) = r.iter().fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            if l.x > high.x || l.y > high.y || h.x < low.x || h.y < low.y {
                continue;
            }
            for i in 0..r.len() {
                e.add(r[i], r[(i + 1) % r.len()]);
            }
        }
        if e.edges.is_empty() {
            (e.cells, e.strips) = (vec![], vec![]);
        }
        e.know_rings();
        e
    }
    fn know_rings(&mut self) {
        let (c, r) = (self.cols as i64, self.rows as i64);
        let mut rings: Vec<u8> = self.cells.iter().map(|c| if c.is_empty() { RINGS + 1 } else { 0 }).collect();
        for back in [false, true] {
            for s in 0..rings.len() as i64 {
                let k = if back { rings.len() as i64 - 1 - s } else { s };
                for (x, y) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] {
                    let (x, y) = if back { (-x, -y) } else { (x, y) };
                    let (i, j) = (k % c + x, k / c + y);
                    if i >= 0 && j >= 0 && i < c && j < r {
                        rings[k as usize] = rings[k as usize].min(rings[(j * c + i) as usize] + 1);
                    }
                }
            }
        }
        for k in 0..rings.len() {
            if rings[k] == 0 {
                continue;
            }
            // Beside a cell without an edge it is the same.
            let left = if k as i64 % c > 0 { rings[k - 1] } else { 0 };
            let mid = || DVec2::new((k as i64 % c) as f64 + 0.5, (k as i64 / c) as f64 + 0.5) * CELL + self.low;
            if if left > 0 { left & INSIDE != 0 } else { self.inside(mid()) } {
                rings[k] |= INSIDE;
            }
        }
        self.rings = rings;
    }
    fn inside(&self, p: DVec2) -> bool {
        let strip = libm::floor((p.y - self.low.y) / STRIP);
        let mut inside = false;
        if strip >= 0.0 && (strip as usize) < self.strips.len() {
            for id in &self.strips[strip as usize] {
                let (a, b) = self.edges[*id as usize];
                if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                    inside = !inside;
                }
            }
        }
        inside
    }
    fn add(&mut self, a: DVec2, b: DVec2) {
        let id = self.edges.len() as u32;
        let (l, h) = (a.min(b) - self.low, a.max(b) - self.low);
        let clip = |v: f64, step: f64, n: usize| (v / step).max(0.0).min(n as f64 - 1.0) as usize;
        if h.y < 0.0 || l.y > self.rows as f64 * CELL {
            return;
        }
        self.edges.push((a, b));
        for s in clip(l.y, STRIP, self.strips.len())..=clip(h.y, STRIP, self.strips.len()) {
            self.strips[s].push(id);
        }
        if h.x < 0.0 || l.x > self.cols as f64 * CELL {
            return;
        }
        for j in clip(l.y, CELL, self.rows)..=clip(h.y, CELL, self.rows) {
            for i in clip(l.x, CELL, self.cols)..=clip(h.x, CELL, self.cols) {
                self.cells[j * self.cols + i].push(id);
            }
        }
    }
    /// Metres to the nearest edge, less than 0 inside, at most `NEAR`.
    fn distance(&self, p: DVec2) -> f64 {
        let q = p - self.low;
        let out = (-q).max(q - DVec2::new(self.cols as f64, self.rows as f64) * CELL).max_element();
        if self.edges.is_empty() || out > NEAR {
            return NEAR;
        }
        let (ci, cj) = (libm::floor(q.x / CELL) as i64, libm::floor(q.y / CELL) as i64);
        let mut best = NEAR * NEAR;
        let here = (ci >= 0 && cj >= 0 && ci < self.cols as i64 && cj < self.rows as i64)
            .then(|| self.rings[cj as usize * self.cols + ci as usize]);
        for ring in (here.unwrap_or(0) & !INSIDE) as i64..=RINGS as i64 {
            // Nothing in this ring of cells is nearer.
            if ring > 0 && sq((ring - 1) as f64 * CELL) > best {
                break;
            }
            for j in cj - ring..=cj + ring {
                let side = (j - cj).abs() == ring;
                let step = if side || ring == 0 { 1 } else { 2 * ring };
                let mut i = ci - ring;
                while i <= ci + ring {
                    if i >= 0 && j >= 0 && (i as usize) < self.cols && (j as usize) < self.rows {
                        for id in &self.cells[j as usize * self.cols + i as usize] {
                            let (a, b) = self.edges[*id as usize];
                            let (ab, ap) = (b - a, p - a);
                            let t = (ap.dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                            best = best.min((ap - ab * t).length_squared());
                        }
                    }
                    i += step;
                }
            }
        }
        // A cell without an edge is inside or outside as a whole.
        let inside = here.filter(|r| *r > 0).map_or_else(|| self.inside(p), |r| r & INSIDE != 0);
        libm::sqrt(best) * if inside { -1.0 } else { 1.0 }
    }
}

/// What a place on the property is, as far as the packed course knows it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Found {
    pub height: f64,
    pub fairway: f64,
    pub green: f64,
    pub bunker: f64,
    pub tee: f64,
    pub path: f64,
    pub shore: f64,
    /// 1 on a beach, -1 on bare rock.
    pub beach: f64,
}

#[derive(Clone, Debug)]
pub struct Baked {
    pub pack: Arc<Pack>,
    at: DVec2,
    ahead: DVec2,
    /// Heights round the hole, then the finer pieces.
    land: Grid,
    fine: Vec<Grid>,
    fields: [Edges; Field::ALL.len()],
    pub sea: bool,
    /// The property has a drawn edge.
    edge: bool,
}

/// What is known on the whole property, by its field.
pub(crate) fn wide(all: &[Outline], (l, h): (DVec2, DVec2)) -> Vec<Edges> {
    let of = |f: Field| Edges::new(all.iter().filter(|o| o.field == f).flat_map(|o| &o.rings), l, h);
    Field::ALL.iter().map(|f| if f.wide() { of(*f) } else { Edges::default() }).collect()
}

impl Baked {
    /// `low` and `high` are corners in the frame of the hole.
    pub fn new(pack: Arc<Pack>, place: &Place, low: DVec2, high: DVec2) -> Option<Self> {
        let a = place.heading.to_radians();
        let mut out = Self {
            at: DVec2::new(place.at.0, place.at.1),
            ahead: DVec2::new(libm::sin(a), libm::cos(a)),
            land: Grid::default(),
            fine: vec![],
            fields: core::array::from_fn(|_| Edges::default()),
            sea: false,
            edge: false,
            pack,
        };
        let corners = [low, high, DVec2::new(low.x, high.y), DVec2::new(high.x, low.y)].map(|p| out.out(p));
        let (l, h) = corners.iter().fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let (l, h) = (l - MARGIN, h + MARGIN);
        out.land = out.pack.inner.window(l, h)?;
        for t in &out.pack.fine {
            let (a, b) = t.bounds();
            if b.cmpgt(l).all() && a.cmplt(h).all() {
                out.fine.push(t.whole()?);
            }
        }
        let all = &out.pack.outlines;
        for (f, e) in Field::ALL.iter().zip(&mut out.fields).filter(|(f, _)| !f.wide()) {
            *e = Edges::new(all.iter().filter(|o| o.field == *f).flat_map(|o| &o.rings), l, h);
        }
        out.sea = all.iter().any(|o| o.field == Field::Water && o.level == 0.0);
        out.edge = all.iter().any(|o| o.field == Field::Bounds);
        Some(out)
    }

    /// Whether a place lies outside the drawn edge of the property, if there is one.
    pub fn beyond(&self, own: DVec2) -> Option<bool> {
        self.edge.then(|| self.fields[Field::Bounds as usize].distance(self.out(own)) > 0.0)
    }

    /// From the frame of the hole to that of the property.
    pub fn out(&self, p: DVec2) -> DVec2 {
        let a = self.ahead;
        DVec2::new(self.at.x + a.y * p.x - a.x * p.y, self.at.y - a.x * p.x - a.y * p.y)
    }
    /// And back.
    pub fn own(&self, p: DVec2) -> DVec2 {
        let (a, q) = (self.ahead, p - self.at);
        DVec2::new(q.x * a.y - q.y * a.x, -(q.x * a.x + q.y * a.y))
    }
    /// A heading of the property in degrees as one of the hole in radians.
    pub fn heading(&self, degrees: f64) -> f64 {
        degrees.to_radians() - libm::atan2(self.ahead.x, self.ahead.y)
    }

    pub fn height(&self, own: DVec2) -> f64 {
        let p = self.out(own);
        let edge = self.land.within(p);
        if edge < 0.0 {
            return self.wide(p);
        }
        for f in &self.fine {
            let w = f.within(p);
            if w > 0.0 {
                let h = f.smooth(p);
                // They go over into the land along a metre.
                return if w >= 1.0 { h } else { mix(self.land.smooth(p), h, smooth(0.0, 1.0, w)) };
            }
        }
        self.land.smooth(p)
    }

    fn wide(&self, p: DVec2) -> f64 {
        match &self.pack.far {
            Some(f) if self.pack.near.height.within(p) < 0.0 => f.height.smooth(p),
            _ => self.pack.near.height.smooth(p),
        }
    }
    fn shore(&self, p: DVec2) -> f64 {
        match &self.pack.far {
            Some(f) if self.pack.near.shore.within(p) < 0.0 => f.shore.straight(p),
            _ => self.pack.near.shore.straight(p),
        }
    }

    fn drawn(&self, f: Field) -> bool {
        !self.edges(f).edges.is_empty()
    }
    fn far(&self, f: Field, p: DVec2) -> f64 {
        self.edges(f).distance(p)
    }
    fn edges(&self, f: Field) -> &Edges {
        if f.wide() { &self.pack.wide[f as usize] } else { &self.fields[f as usize] }
    }

    /// How much of the ground past the rough was drawn here, if the property has any.
    pub fn waste(&self, own: DVec2) -> Option<f64> {
        self.drawn(Field::Waste).then(|| 1.0 - smooth(-3.0, 3.0, self.far(Field::Waste, self.out(own))))
    }

    /// Whether there is any white water.
    pub fn has_surf(&self) -> bool {
        self.sea && (self.drawn(Field::Surf) || self.drawn(Field::Rock))
    }
    /// White water from 0 to 1: where it was drawn, and a little round every rock.
    pub fn surf(&self, own: DVec2) -> f64 {
        let p = self.out(own);
        let shore = self.shore(p);
        if !(-NEAR * 4.0..6.0).contains(&shore) {
            return 0.0;
        }
        let drawn = 1.0 - smooth(-3.0, 7.0, self.far(Field::Surf, p));
        let rock = 0.85 * (1.0 - smooth(0.5, 13.0, self.far(Field::Rock, p)));
        drawn.max(rock)
    }

    pub(crate) fn find(&self, own: DVec2) -> Found {
        let p = self.out(own);
        let height = self.height(own);
        let coarse = self.shore(p);
        if self.land.within(p) < 0.0 {
            let mown = if self.pack.mown.within(p) < 0.0 { 200.0 } else { self.pack.mown.straight(p) };
            let low = height > 0.0 && height < 2.5 && coarse < 30.0;
            let beach = if coarse < 60.0 && (self.drawn(Field::Rock) || self.drawn(Field::Beach)) {
                self.beach(p)
            } else if low {
                1.0
            } else {
                0.0
            };
            let far = 199.0;
            return Found { height, fairway: mown, green: far, bunker: 99.0, tee: far, path: 99.0, shore: coarse, beach };
        }
        let d = |f: Field| self.fields[f as usize].distance(p);
        // Far from an edge the coarse grids know it well enough.
        let long = |v: f64, coarse: f64| if v.abs() < NEAR { v } else { coarse.abs().max(NEAR) * v.signum() };
        let mown = || self.pack.mown.straight(p);
        let fairway = d(Field::Fairway);
        let rest = |v: f64| if v < NEAR { v } else { 99.0 };
        let green = d(Field::Green);
        Found {
            height,
            fairway: if fairway < NEAR { fairway } else { mown().max(NEAR) },
            green: if green < NEAR { green } else { 199.0 },
            bunker: rest(d(Field::Bunker)),
            tee: rest(d(Field::Tee)),
            path: rest(d(Field::Path)),
            shore: long(d(Field::Water), coarse),
            beach: self.beach(p),
        }
    }
    fn beach(&self, p: DVec2) -> f64 {
        let sand = 1.0 - smooth(-10.0, 10.0, self.far(Field::Beach, p));
        let rock = 1.0 - smooth(-1.5, 1.5, self.far(Field::Rock, p));
        mix(sand, -1.0, rock)
    }

    /// Ponds of the property near this hole: outline in the hole's frame, height of the water.
    pub fn ponds(&self) -> Vec<(Vec<DVec2>, f64)> {
        let near = |o: &&Outline| o.field == Field::Water && o.level != 0.0;
        let here = |r: &&Vec<DVec2>| r.iter().any(|p| self.land.within(*p) > 0.0);
        let all = self.pack.outlines.iter().filter(near);
        all.filter_map(|o| Some((o.rings.first().filter(here)?.iter().map(|p| self.own(*p)).collect(), o.level))).collect()
    }
}

impl Hole {
    /// Every point the line of play goes through after the tee, in the frame of the hole.
    pub fn way(&self) -> Vec<DVec2> {
        let via = self.place.iter().flat_map(|p| &p.via);
        via.map(|p| crate::terrain::world(*p)).collect()
    }
}
