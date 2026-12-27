// SPDX-License-Identifier: Apache-2.0
//! Lays the holes of a course, each with a land of its own by the formula, on one property and
//! writes it as a course folder.

use crate::{
    Result,
    country::{Claim, Country, Sketch, line_distance},
};
use fairwhirl_content::{
    Course, HoleMap,
    baked::Baked,
    course, courses, hole_seed,
    shape::{outline, smooth},
    terrain::{Spot, is_town},
};
use fairwhirl_core::{Ground, Rng};
use fairwhirl_course::{
    Building, Folder, Plant,
    contour::{area, areas, fewer, rings},
    files::{About, FORMAT, Hole, Scene, Source, Water, What},
    heights::{Grid, Land},
    pack,
    svg::Shape,
};
use glam::DVec2;
use serde::Deserialize;
use std::{fs, path::Path};

/// `property.toml`: where the holes lie.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    course: String,
    size: f64,
    /// East, north and heading of each back tee.
    holes: Vec<[f64; 3]>,
    #[serde(default)]
    country: Sketch,
    #[serde(default, rename = "town")]
    towns: Vec<Town>,
    /// Narrow waters with steep banks.
    #[serde(default, rename = "channel")]
    channels: Vec<Channel>,
    /// Set pieces that belong to no hole.
    #[serde(default, rename = "site")]
    sites: Vec<Piece>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Town {
    at: [f64; 2],
    /// Heading that its houses look to.
    look: f64,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Channel {
    line: Vec<[f64; 2]>,
    wide: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Piece {
    model: String,
    at: [f64; 2],
    #[serde(default)]
    turn: f64,
    #[serde(default = "one")]
    size: f64,
}

fn one() -> f64 {
    1.0
}

struct Lot {
    map: HoleMap,
    at: DVec2,
    heading: f64,
    ahead: DVec2,
}

impl Lot {
    fn own(&self, p: DVec2) -> DVec2 {
        let q = p - self.at;
        DVec2::new(q.dot(DVec2::new(self.ahead.y, -self.ahead.x)), -q.dot(self.ahead))
    }
    fn out(&self, w: DVec2) -> DVec2 {
        self.at + DVec2::new(self.ahead.y, -self.ahead.x) * w.x - self.ahead * w.y
    }
    fn off(&self, p: DVec2) -> f64 {
        self.map.land.axis().near(self.own(p)).distance
    }
}

struct Property {
    lots: Vec<Lot>,
    /// How near the lines of play of two holes come.
    gaps: Vec<Vec<f64>>,
    country: Country,
    channels: Vec<Channel>,
}

impl Property {
    fn new(c: &Course, plan: &Plan) -> Self {
        let lot = |(i, h): (usize, &[f64; 3])| {
            let a = h[2].to_radians();
            Lot {
                map: HoleMap::new(&c.holes[i], hole_seed(c, i), 0),
                at: DVec2::new(h[0], h[1]),
                heading: h[2],
                ahead: DVec2::new(a.sin(), a.cos()),
            }
        };
        let lots: Vec<Lot> = plan.holes.iter().enumerate().map(lot).collect();
        let lines: Vec<Vec<DVec2>> = lots.iter().map(|l| l.map.land.axis().points.iter().map(|p| l.out(*p)).collect()).collect();
        let near =
            |a: &Vec<DVec2>, b: &Vec<DVec2>| a.iter().flat_map(|p| b.iter().map(|q| p.distance(*q))).fold(f64::MAX, f64::min);
        let gaps = lines.iter().map(|a| lines.iter().map(|b| near(a, b)).collect()).collect();
        let ask = |p: DVec2| {
            let far: Vec<(usize, f64)> = lots.iter().enumerate().map(|(i, l)| (i, l.off(p))).filter(|t| t.1 < 340.0).collect();
            let weight = |d: f64| 1.0 / (d + 15.0).powi(5);
            let sum: f64 = far.iter().map(|t| weight(t.1)).sum();
            let claim = |(i, off): (usize, f64)| {
                let (m, w) = (&lots[i].map, lots[i].own(p));
                let s = m.land.spot(w);
                let sea = m.land.has_sea();
                let shore = if sea { s.shore as f64 } else { 200.0 };
                let height = if m.covers(w.x, w.y) { m.height(w.x, w.y) } else { s.height as f64 };
                (weight(off) / sum, Claim { off, shore, height, beach: s.beach as f64, sea })
            };
            far.into_iter().map(claim).collect()
        };
        let country = Country::new(plan.country.clone(), ask);
        Self { lots, gaps, country, channels: plan.channels.clone() }
    }

    /// Holes that shape this place, with their shares, and the share of the country behind them.
    fn shares(&self, p: DVec2) -> (Vec<(usize, f64)>, f64, f64) {
        let far: Vec<(usize, f64)> =
            self.lots.iter().enumerate().filter(|l| l.1.at.distance(p) < 900.0).map(|(i, l)| (i, l.off(p))).collect();
        let far: Vec<_> = far.into_iter().filter(|t| t.1 < 230.0).collect();
        let near = far.iter().map(|t| t.1).fold(f64::MAX, f64::min);
        let behind = smooth(62.0, 130.0, near);
        let share = |(i, d): &(usize, f64)| {
            far.iter().filter(|o| o.0 != *i).fold(1.0 - smooth(140.0, 228.0, *d), |k, (j, e)| {
                let core = (self.gaps[*i][*j] * 0.36).min(42.0);
                let (a, b) = ((d - core).max(0.0), (e - core).max(0.0));
                let give = if a + b > 0.0 { smooth(0.0, 1.0, a / (a + b)) } else { 0.5 };
                k * (1.0 - give * (1.0 - smooth(140.0, 228.0, *e)))
            })
        };
        let all: Vec<(usize, f64)> = far.iter().map(|t| (t.0, share(t))).filter(|t| t.1 > 1e-6).collect();
        let sum: f64 = all.iter().map(|t| t.1).sum();
        if sum <= 0.0 {
            return (vec![], 1.0, near);
        }
        (all.into_iter().map(|(i, k)| (i, k / sum * (1.0 - behind))).collect(), behind, near)
    }

    fn height(&self, p: DVec2) -> f64 {
        let (all, behind, off) = self.shares(p);
        // The land that is played today, not the formula behind it.
        let own = |(i, k): &(usize, f64)| {
            let w = self.lots[*i].own(p);
            if *k > 0.0 { self.lots[*i].map.height(w.x, w.y) * k } else { 0.0 }
        };
        let h = all.iter().map(own).sum::<f64>() + if behind > 0.0 { self.country.height(p, off) * behind } else { 0.0 };
        let bed = |c: &Channel| -2.2 + 1.1 * (line_distance(&c.line, p) - c.wide * 0.5).max(0.0);
        self.channels.iter().map(bed).fold(h, f64::min)
    }

    /// Whether this hole is nearer than any other.
    fn mine(&self, i: usize, p: DVec2) -> bool {
        let d = self.lots[i].off(p);
        self.lots.iter().enumerate().all(|(j, l)| j == i || l.at.distance(p) > 900.0 || l.off(p) >= d)
    }
}

/// Outlines of the ground of a hole, on its own grid of a metre.
fn drawn(land: &Property, i: usize) -> Vec<Shape> {
    let lot = &land.lots[i];
    let m = &lot.map;
    let place = |x: f64, y: f64| m.origin + DVec2::new(x, y);
    let mine: Vec<bool> =
        (0..m.cols * m.rows).map(|k| land.mine(i, lot.out(place((k % m.cols) as f64, (k / m.cols) as f64)))).collect();
    type Pick = fn(&Spot) -> f64;
    let kinds: [(What, Pick); 6] = [
        (What::Fairway, |s| (s.fairway as f64).max(3.0 - s.shore as f64)),
        (What::Green, |s| s.green as f64),
        (What::Bunker, |s| s.bunker as f64),
        (What::Tee, |s| s.tee as f64),
        (What::Path, |s| s.path as f64),
        (What::Beach, |s| ((0.5 - s.beach) * 20.0).max(s.shore - 15.0).max(-8.0 - s.shore) as f64),
    ];
    let mut out = vec![];
    for (what, pick) in kinds {
        let at = |x: usize, y: usize| {
            let k = y * m.cols + x;
            if mine[k] { pick(&m.grid[k]) } else { 5.0 }
        };
        for (n, a) in areas(rings(m.cols, m.rows, at)).into_iter().filter(|a| area(&a[0]) > 3.0).enumerate() {
            let ring = |r: &Vec<DVec2>| fewer(r, 0.03).iter().map(|p| lot.out(place(p.x, p.y))).collect();
            let rings = a.iter().map(ring).collect();
            let layer = Some(if what == What::Path { 98 } else { i as u32 + 1 });
            out.push(Shape { what, layer, name: format!("{}-{}-{}", what.label(), i + 1, n + 1), rings });
        }
    }
    for (n, (edge, _)) in m.land.ponds().iter().enumerate() {
        let rings = vec![edge.iter().map(|p| lot.out(*p)).collect()];
        out.push(Shape { what: What::Water, layer: Some(i as u32 + 1), name: format!("pond-{}-{}", i + 1, n + 1), rings });
    }
    out
}

/// Finer heights where a ball rolls slowly or lies in sand.
fn fine(land: &Property, shapes: &[Shape]) -> Vec<Grid> {
    let room = |w: What| match w {
        What::Green => Some(6.0),
        What::Bunker | What::Tee => Some(3.0),
        _ => None,
    };
    let mut all: Vec<(DVec2, DVec2)> = shapes
        .iter()
        .filter_map(|s| room(s.what).map(|r| (s.bounds(), r)))
        .map(|((l, h), r)| ((l - r).floor(), (h + r).ceil()))
        .collect();
    // Pieces that touch become one.
    'again: loop {
        for i in 0..all.len() {
            for j in 0..i {
                let (a, b) = (all[i], all[j]);
                if a.0.cmple(b.1 + 1.0).all() && b.0.cmple(a.1 + 1.0).all() {
                    all[j] = (a.0.min(b.0), a.1.max(b.1));
                    all.swap_remove(i);
                    continue 'again;
                }
            }
        }
        break;
    }
    let grid = |(l, h): &(DVec2, DVec2)| {
        let n = ((*h - *l) / 0.25).round();
        Grid::new(*l, 0.25, n.x as usize + 1, n.y as usize + 1, |p| land.height(p)).coarser(0.0001)
    };
    all.iter().map(grid).collect()
}

/// Where the game puts the sun on a hole by itself: over the shoulder, away from the sea.
fn sun(m: &HoleMap) -> f64 {
    let mid = m.land.axis().at(m.length() * 0.5);
    let sea = |x: f64| m.land.spot(mid + DVec2::new(x, 0.0)).shore;
    if sea(160.0) < sea(-160.0) { -128.0 } else { 128.0 }
}

fn text(c: &Course, f: &mut Folder, land: &Property) {
    for (i, l) in land.lots.iter().enumerate() {
        let (h, m) = (&c.holes[i], &l.map);
        let at = |p: DVec2| {
            let q = l.out(p);
            [(q.x * 1000.0).round() / 1000.0, (q.y * 1000.0).round() / 1000.0]
        };
        let mut tees: Vec<[f64; 2]> = m.land.tees().iter().map(|t| at(t.at)).collect();
        tees.dedup();
        let way = |p: &&(f64, f64, f64)| {
            let q = DVec2::new(p.0, -p.1);
            q.length() > 30.0 && q.distance(m.land.green_at()) > 25.0
        };
        let point = |p: &(f64, f64, f64)| at(DVec2::new(p.0, -p.1));
        f.holes.holes.push(Hole {
            number: i as u32 + 1,
            par: Some(h.par),
            index: Some(h.index),
            tees,
            via: Some(h.fairway.iter().filter(way).map(point).collect()),
            green: Some(at(m.land.green_at())),
            pins: (0..h.green.pins.len()).map(|k| at(HoleMap::new(h, hole_seed(c, i), k).pin)).collect(),
            heading: Some(l.heading),
            fairway: Some(h.fairway.iter().map(|p| (point(p), p.2)).map(|(q, w)| [q[0], q[1], w]).collect()),
        });
        for (edge, level) in m.land.ponds() {
            let mid = edge.iter().sum::<DVec2>() / edge.len() as f64;
            // The middle of a bent stream may lie on its bank.
            let inside = edge.iter().map(|p| *p + (mid - *p).normalize_or_zero() * 1.5).find(|p| outline(edge, *p) < -0.5);
            f.holes
                .waters
                .push(Water { at: at(if outline(edge, mid) < -0.5 { mid } else { inside.unwrap_or(mid) }), level: *level });
        }
        f.game.holes.push(Scene {
            number: i as u32 + 1,
            name: h.name.clone(),
            tip: h.tip.clone(),
            sky: h.sky,
            sun: Some((sun(m) + l.heading).rem_euclid(360.0)),
            wind: [h.wind.0, (h.wind.1 + l.heading).rem_euclid(360.0)],
            crowd: h.crowd.iter().map(|(x, d, n)| (at(DVec2::new(*x, -*d)), *n)).map(|(p, n)| (p[0], p[1], n)).collect(),
        });
        for p in &m.plants {
            let q = l.out(DVec2::new(p.pos.x, p.pos.z));
            if land.mine(i, q) {
                let turn = p.turn.to_degrees() + l.heading;
                let height = p.kind.build().height * p.scale;
                f.plants.push(Plant { kind: p.kind.file().into(), at: q, height, turn: turn.rem_euclid(360.0), low: false });
            }
        }
        for (name, p, turn, size) in m.sites.iter().filter(|s| !is_town(&s.0)) {
            let q = l.out(DVec2::new(p.x, p.z));
            let boat = ["sailboat_a", "sailboat_b", "yacht", "fishing_boat"].contains(&name.as_str());
            let alone = f.buildings.iter().all(|b| b.at.distance(q) > 35.0);
            let stack = name.starts_with("stack_") && l.off(q) < 190.0 && land.height(q) < -1.0;
            if stack || if boat { alone && land.height(q) < -1.5 } else { l.off(q) < 100.0 && land.mine(i, q) } {
                let turn = (turn.to_degrees() + l.heading).rem_euclid(360.0);
                f.buildings.push(Building { model: name.clone(), at: q, turn, size: *size });
            }
        }
    }
}

/// The sea of the property as outlines, from its heights.
fn sea(g: &Grid) -> Vec<Shape> {
    let by = 2;
    let (cols, rows) = ((g.cols - 1) / by + 1, (g.rows - 1) / by + 1);
    let at = |x: usize, y: usize| g.low + g.unit * g.cells[y * by * g.cols + x * by] as f64;
    let step = g.step.x * by as f64;
    let ring = |r: &Vec<DVec2>| fewer(r, 0.12).iter().map(|p| g.corner + *p * step).collect();
    let all = areas(rings(cols, rows, at)).into_iter().filter(|a| area(&a[0]) * step * step > 60.0);
    let shape = |(i, a): (usize, Vec<Vec<DVec2>>)| {
        let rings = a.iter().filter(|r| area(r).abs() * step * step > 20.0).map(ring).collect();
        Shape { what: What::Water, layer: Some(99), name: format!("sea-{}", i + 1), rings }
    };
    all.enumerate().map(shape).collect()
}

/// Towns and what grows between the holes. They need the finished land, so the course is packed once before.
fn settle(f: &mut Folder, land: &Property, plan: &Plan) -> Result {
    let open = |f: &Folder| -> Result<Course> { Ok(course::open(&pack::pack(f)?)?) };
    let c = open(f)?;
    let nearest =
        |p: DVec2| (0..land.lots.len()).min_by(|a, b| land.lots[*a].off(p).total_cmp(&land.lots[*b].off(p))).unwrap_or(0);
    let plant = |b: &Baked, p: &fairwhirl_content::terrain::Plant, heading: f64| Plant {
        kind: p.kind.file().into(),
        at: b.out(DVec2::new(p.pos.x, p.pos.z)),
        height: p.kind.build().height * p.scale,
        turn: (p.turn.to_degrees() + heading).rem_euclid(360.0),
        low: true,
    };
    for (i, t) in plan.towns.iter().enumerate() {
        let k = nearest(t.at.into());
        let m = HoleMap::of(&c, k, 0);
        let (b, heading) = (m.land.baked().ok_or("no land")?, land.lots[k].heading);
        let a = (t.look - heading).to_radians();
        let (homes, gardens) = m.town(b.own(t.at.into()), DVec2::new(a.sin(), -a.cos()), &mut Rng::new(77 + i as u64));
        println!("town {}: {} houses", i + 1, homes.len());
        for (model, p, turn, size) in homes {
            let turn = (turn.to_degrees() + heading).rem_euclid(360.0);
            f.buildings.push(Building { model, at: b.out(DVec2::new(p.x, p.z)), turn, size });
        }
        f.plants.extend(gardens.iter().map(|p| plant(b, p, heading)));
    }
    let c = open(f)?;
    let old = f.plants.len();
    for i in 0..land.lots.len() {
        let m = HoleMap::of(&c, i, 0);
        let b = m.land.baked().ok_or("no land")?;
        let keep = |w: DVec2| {
            let p = b.out(w);
            let off = land.lots[i].off(p);
            land.mine(i, p) && off < 1000.0
        };
        let seen = m.scenery(0.0, 1.0, 0).len();
        let all = m.wild_plants(1000.0, 8.0, hole_seed(&c, i), keep);
        f.plants.extend(all[seen..].iter().map(|p| plant(b, p, land.lots[i].heading)));
    }
    isles(f, &c, land)?;
    println!("{} plants between the holes", f.plants.len() - old);
    Ok(())
}

/// The land around, 8 m apart. Far away the game draws a corner every 48 m only, so what is smaller goes:
/// ridges would be seen as rows of pyramids.
fn far(land: &Property) -> Grid {
    const N: usize = 1025;
    let low = DVec2::splat(-4096.0);
    let sharp = Grid::new(low, 8.0, N, N, |p| land.height(p));
    let at = |v: &[f64], i: i64, j: i64| v[(j.clamp(0, N as i64 - 1) * N as i64 + i.clamp(0, N as i64 - 1)) as usize];
    let first: Vec<f64> = sharp.cells.iter().map(|c| sharp.low + sharp.unit * f64::from(*c)).collect();
    let mut soft = first.clone();
    for (x, y) in [(1i64, 0i64), (0, 1), (1, 0), (0, 1)] {
        let mean = |k: usize| {
            let (i, j) = ((k % N) as i64, (k / N) as i64);
            (-3..=3).map(|d| at(&soft, i + x * d, j + y * d)).sum::<f64>() / 7.0
        };
        soft = (0..N * N).map(mean).collect();
    }
    Grid::new(low, 8.0, N, N, |p| {
        let q = ((p - low) / 8.0).round();
        let k = q.y as usize * N + q.x as usize;
        // The coast stays where it is.
        let w = smooth(1100.0, 1500.0, p.abs().max_element()) * smooth(2.0, 16.0, first[k]);
        first[k] + (soft[k] - first[k]) * w
    })
    .coarser(0.02)
}

/// Trees on what is only seen from far away, further apart and a little larger.
fn isles(f: &mut Folder, c: &Course, land: &Property) -> Result {
    let m = HoleMap::of(c, 0, 0);
    let b = m.land.baked().ok_or("no land")?;
    let mut r = Rng::new(4711);
    let kinds: Vec<_> = c.holes[0].scenery.iter().filter(|k| k.0.is_tree()).copied().collect();
    let all: f64 = kinds.iter().map(|k| k.1).sum();
    let half = (3000.0 / 13.0) as i32;
    for (i, j) in (-half..=half).flat_map(|i| (-half..=half).map(move |j| (i, j))) {
        let p = DVec2::new(f64::from(i) + r.unit(), f64::from(j) + r.unit()) * 13.0;
        let (luck, mut kin, size, turn) = (r.unit(), r.unit() * all, r.range(1.0, 1.5), r.range(0.0, 360.0));
        if land.lots.iter().any(|l| l.off(p) < 1000.0) || p.length() > 3000.0 {
            continue;
        }
        let h = land.country.height(p, 999.0);
        let fall = [DVec2::X, DVec2::Y].map(|d| (land.country.height(p + d * 6.0, 999.0) - h) / 6.0);
        let steep = DVec2::from(fall).length();
        let wood = m.land.wild(b.own(p), 99.0, 1.0 / (1.0 + steep * steep).sqrt()).wood;
        if h < 3.0 || steep > 0.8 || luck > 0.75 * wood + 0.04 {
            continue;
        }
        let kind = kinds.iter().find(|k| {
            kin -= k.1;
            kin <= 0.0
        });
        let Some((kind, _)) = kind.or(kinds.last()) else { continue };
        f.plants.push(Plant { kind: kind.file().into(), at: p, height: kind.build().height * size, turn, low: true });
    }
    Ok(())
}

pub fn run(plan: &str, out: &str) -> Result {
    let plan: Plan = toml::from_str(&fs::read_to_string(plan)?)?;
    let all = courses();
    let c = all.iter().find(|c| c.id == plan.course && c.pack.is_none()).ok_or("no such course")?;
    let land = Property::new(c, &plan);
    println!("the coast is drawn");
    let points = (plan.size / 0.5) as usize + 1;
    let inner = Grid::new(DVec2::splat(-plan.size * 0.5), 0.5, points, points, |p| land.height(p)).coarser(0.004);
    println!("heights are done");
    let mut shapes = sea(&inner);
    shapes.extend((0..land.lots.len()).flat_map(|i| drawn(&land, i)));
    let outer = far(&land);
    let mut f = Folder {
        about: About {
            format: FORMAT,
            id: c.id.clone(),
            name: c.name.clone(),
            version: 1,
            place: c.place.clone(),
            blurb: c.blurb.clone(),
            setting: c.setting,
            difficulty: c.difficulty,
            altitude: c.altitude,
            celsius: c.celsius,
            size: [plan.size; 2],
            sources: vec![Source {
                what: "everything".into(),
                author: "Fairwhirl".into(),
                licence: "CC0-1.0".into(),
                ..Source::default()
            }],
            ..About::default()
        },
        ..Folder::default()
    };
    f.about.colours.insert(What::Beach.fill().into(), "beach".into());
    f.land = Land { inner, outer: Some(outer), fine: fine(&land, &shapes) };
    println!("{} shapes, {} finer pieces", shapes.len(), f.land.fine.len());
    f.drawing.shapes = shapes;
    f.holes.beside = fairwhirl_course::files::beside();
    (f.game.shape, f.game.look, f.game.scenery) = (c.shape, c.look.clone(), c.scenery.clone());
    text(c, &mut f, &land);
    f.buildings.extend(plan.sites.iter().map(|s| Building {
        model: s.model.clone(),
        at: s.at.into(),
        turn: s.turn,
        size: s.size,
    }));
    settle(&mut f, &land, &plan)?;
    f.write(Path::new(out))?;
    println!("{} plants, {} buildings, written to {out}", f.plants.len(), f.buildings.len());
    Ok(())
}
