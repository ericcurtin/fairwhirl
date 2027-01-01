// SPDX-License-Identifier: Apache-2.0
//! Looks a course over: is it complete, fair, playable from every tee, free of
//! people in the line of play, and unlike every other course? Used by the
//! tests and by `cargo xtask course`.

use crate::{
    HoleMap, bot,
    course::Course,
    course::Hole,
    hole_seed,
    shape::{Line, outline},
    terrain::{in_way, world},
};
use alloc::{format, string::String, vec, vec::Vec};
use fairwhirl_core::{Air, Ground, Rng, Surface, round::PuttRule, swing::Skill};
use glam::{DVec2, DVec3};

/// What was found: faults that must be fixed, and a line about each hole.
#[derive(Clone, Debug, Default)]
pub struct Review {
    pub faults: Vec<String>,
    pub notes: Vec<String>,
    /// Average strokes of the bot for a round.
    pub average: f64,
}

/// Runs a job for each hole at once.
pub fn each_hole<T: Send>(c: &Course, job: impl Fn(usize, &Hole) -> T + Sync) -> Vec<T> {
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let mut out: Vec<Option<T>> = c.holes.iter().map(|_| None).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots = std::sync::Mutex::new(&mut out);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(h) = c.holes.get(i) else { break };
                    let v = job(i, h);
                    if let Ok(mut o) = slots.lock() {
                        o[i] = Some(v);
                    }
                }
            });
        }
    });
    out.into_iter().flatten().collect()
}

/// Everything that can be said without looking.
pub fn review(c: &Course) -> Review {
    let mut r = Review::default();
    let n = c.holes.len();
    if n != 9 && n != 18 {
        r.faults.push(format!("{n} holes, neither 9 nor 18"));
    }
    let par: u32 = c.holes.iter().map(|h| h.par).sum();
    let usual = if n == 9 { 34..=37 } else { 69..=73 };
    if !usual.contains(&par) {
        r.faults.push(format!("par {par}, wanted {} to {}", usual.start(), usual.end()));
    }
    let mut index: Vec<u32> = c.holes.iter().map(|h| h.index).collect();
    index.sort();
    if index != (1..=n as u32).collect::<Vec<_>>() {
        r.faults.push(format!("the stroke indexes are not 1 to {n}, once each"));
    }
    let found = each_hole(c, |i, h| hole(c, i, h));
    let mut short = 0;
    for f in found {
        r.faults.extend(f.faults);
        r.notes.push(f.note);
        r.average += f.average;
        short += f.shorter;
    }
    if !(58.0..88.0).contains(&(r.average * 18.0 / n.max(1) as f64)) {
        r.faults.push(format!("the bot needs {:.1} strokes a round", r.average));
    }
    // Two for each hole, 26 of 36 in a round of 18.
    let all = n as u32 * 2;
    if short * 36 < all * 26 {
        r.faults.push(format!("only {short} of {all} shorter tees have room"));
    }
    r
}

struct Found {
    faults: Vec<String>,
    note: String,
    average: f64,
    shorter: u32,
}

fn hole(c: &Course, i: usize, h: &Hole) -> Found {
    let mut faults = Vec::new();
    let mut bad = |s: String| faults.push(format!("hole {} {}: {s}", i + 1, h.name));
    let bag = bot::Bag::new(Skill::default());
    let seed = hole_seed(c, i);
    let mut scores = Vec::new();
    let (mut note, mut shorter) = (String::new(), 0);
    for pin in 0..h.green.pins.len() {
        let m = HoleMap::new(h, seed, pin);
        if m.surface(m.pin.x, m.pin.y) != Surface::Green {
            bad(format!("pin {pin} is off the green"));
        }
        let n = m.normal(m.pin.x, m.pin.y);
        let slope = n.x.hypot(n.z) / n.y * 100.0;
        if slope > 4.5 {
            bad(format!("pin {pin} is on a {slope:.1}% slope"));
        }
        for p in in_the_way(&m) {
            bad(format!("pin {pin}: {p}"));
        }
        if pin > 0 {
            continue;
        }
        if m.surface(0.0, 0.0) != Surface::Tee {
            bad("the back tee is not on dry land".into());
        }
        if let Some(w) = wall(&m) {
            bad(w);
        }
        // One piece by itself looks like a parcel, and nobody builds in a bunker.
        for (n, s) in m.sites.iter().enumerate().filter(|(_, s)| s.0 == "wall") {
            let joins = |o: DVec3| flat(o).distance(flat(s.1)) < 4.2 && (o.y - s.1.y).abs() < 0.6;
            let next = m.sites.iter().enumerate().any(|(k, o)| k != n && o.0 == "wall" && joins(o.1));
            let on = m.surface(s.1.x, s.1.z);
            if !next || !matches!(on, Surface::Rough | Surface::DeepRough) {
                bad(format!("a piece of wall at ({:.0}, {:.0}) on {on:?}, with others beside it: {next}", s.1.x, -s.1.z));
            }
        }
        let near = |c: DVec2, r: f64| m.people.iter().filter(|p| flat(p.pos).distance(c) < r).count();
        let (at_tee, at_green) = (near(DVec2::ZERO, 32.0), near(m.pin, 75.0));
        if at_tee < 6 || at_green < 12 {
            bad(format!("only {at_tee} people at the tee and {at_green} at the green (wanted 6 and 12)"));
        }
        let len = m.length();
        let ok = match h.par {
            3 => 95.0..225.0,
            4 => 230.0..450.0,
            _ => 420.0..580.0,
        };
        if !ok.contains(&len) {
            bad(format!("{len:.0} m is odd for a par {}", h.par));
        }
        for seed in 0..3 {
            scores.push(bot::play_hole(&m, &bag, 0.8, Air::default(), PuttRule::default(), &mut Rng::new(seed)).score);
        }
        if scores.iter().min().is_some_and(|s| *s > h.par + 1) || scores.iter().any(|s| *s > h.par + 3) {
            bad(format!("plays too hard: {scores:?}"));
        }
        note = format!("{:2} {:20} par {} {len:4.0} m  bot {scores:?} ", i + 1, h.name, h.par);
        let short = bot::Bag::new(Skill { strength: 0.75, ..Skill::default() });
        for tee in 0..3 {
            let f = m.facts_from(tee);
            if m.surface(f.tee.x, f.tee.z) != Surface::Tee {
                bad(format!("tee {tee} is on {:?}", m.surface(f.tee.x, f.tee.z)));
            }
            let n = m.normal(f.tee.x, f.tee.z);
            if n.x.hypot(n.z) / n.y > 0.03 {
                bad(format!("tee {tee} slopes {:.1}%", n.x.hypot(n.z) / n.y * 100.0));
            }
            if tee > 0 {
                shorter += (m.length_from(tee) < m.length_from(tee - 1) - 8.0) as u32;
                let r = bot::play_from(&m, tee, &short, 0.7, Air::default(), PuttRule::default(), &mut Rng::new(3));
                note += &format!(" {:.0} m ({})", m.length_from(tee), r.score);
                if r.score > h.par + 4 {
                    bad(format!("tee {tee}: the bot needs {}", r.score));
                }
            }
        }
    }
    Found { faults, note, average: scores.iter().sum::<u32>() as f64 / scores.len().max(1) as f64, shorter }
}

fn flat(p: DVec3) -> DVec2 {
    DVec2::new(p.x, p.z)
}

/// A face too steep to play over just in front of or beside the green.
fn wall(m: &HoleMap) -> Option<String> {
    let limit = if m.land.has_sea() { 1.6 } else { 0.9 };
    let mut worst = (0.0f64, DVec2::ZERO);
    for z in 0..m.rows {
        for x in 0..m.cols {
            let s = &m.grid[z * m.cols + x];
            // Cliffs belong at the sea.
            let cliff = m.land.has_sea() && s.shore < 14.0 && s.beach < 0.5;
            if s.green < 0.5 || s.green > 16.0 || s.bunker < 2.0 || s.shore < 1.5 || cliff {
                continue;
            }
            let p = m.origin + DVec2::new(x as f64, z as f64) * crate::terrain::CELL;
            let n = m.normal(p.x, p.y);
            let up = n.x.hypot(n.z) / n.y;
            if up > worst.0 {
                worst = (up, p);
            }
        }
    }
    (worst.0 > limit).then(|| format!("a wall of {:.0}% by the green at ({:.0}, {:.0})", worst.0 * 100.0, worst.1.x, -worst.1.y))
}

/// People and movable things that stand where a ball may come.
fn in_the_way(m: &HoleMap) -> Vec<String> {
    let props =
        m.sites.iter().filter(|s| ["bench", "parasol", "cart"].contains(&s.0.as_str())).map(|s| (s.0.as_str(), flat(s.1)));
    let people = m.people.iter().map(|p| ("a person", flat(p.pos)));
    let posts = m.ropes.iter().flatten().map(|p| ("a rope", flat(*p)));
    let mut out: Vec<String> = people
        .chain(posts)
        .chain(props)
        .filter(|(_, p)| {
            // Straight at the pin of the day as well.
            let line = m.hole.par == 3 && m.land.tees().iter().any(|t| in_way(t.at, m.pin, *p, 8.0, 0.13));
            line || m.in_tee_lane(*p) || m.on_approach(*p)
        })
        .map(|(what, p)| format!("{what} is in the line of play at ({:.0}, {:.0})", p.x, -p.y))
        .collect();
    out.dedup();
    out
}

/// The plan of a hole in numbers, for telling holes apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    length: f64,
    /// Sideways offset and height at eight places along the hole.
    bend: [f64; 8],
    rise: [f64; 8],
    /// Sand, water and trees at eight places in five lanes, 0 to 1.
    hazards: [[[f64; 3]; 5]; 8],
    green: [f64; 6],
}

impl Plan {
    pub fn new(h: &Hole) -> Self {
        let green = world(h.green.at);
        let mut knots = vec![(DVec2::ZERO, 0.0)];
        knots.extend(
            h.fairway.iter().map(|p| (world((p.0, p.1)), 0.0)).filter(|p| p.0.length() > 30.0 && p.0.distance(green) > 25.0),
        );
        knots.push((green, 0.0));
        let line = Line::new(&knots);
        let length = line.length();
        let height = |a: f64| {
            let i = h.rise.partition_point(|r| r.0 <= a).clamp(1, h.rise.len().max(2) - 1);
            let (a0, b0) = (h.rise[i - 1], h.rise.get(i).copied().unwrap_or(h.rise[i - 1]));
            a0.1 + (b0.1 - a0.1) * ((a - a0.0) / (b0.0 - a0.0).max(1e-6)).clamp(0.0, 1.0)
        };
        let share = |i: usize| length * (i as f64 + 1.0) / 8.0;
        let water: Vec<Vec<DVec2>> =
            h.sea.iter().chain(h.ponds.iter().map(|p| &p.edge)).map(|e| e.iter().map(|p| world(*p)).collect()).collect();
        let near = |p: DVec2, at: DVec2, reach: f64| (1.0 - p.distance(at) / reach).max(0.0);
        let hazards = std::array::from_fn(|i| {
            let (p, q) = (line.at(share(i) - length / 16.0), line.at(share(i)));
            let right = (q - p).normalize_or(DVec2::NEG_Y).perp();
            std::array::from_fn(|l| {
                let at = p + right * (l as f64 - 2.0) * 20.0;
                let sand: f64 = h.bunkers.iter().map(|b| near(at, world(b.at()), 26.0 + b.size().0)).sum();
                let wet = water.iter().map(|e| outline(e, at)).fold(f64::MAX, f64::min);
                let trees: f64 = h
                    .woods
                    .iter()
                    .filter(|w| w.mix.iter().any(|k| k.is_tree()))
                    .map(|w| near(at, world(w.at), w.size.0.max(w.size.1) + 12.0) * (w.n as f64 / 25.0).min(1.0))
                    .sum();
                [(sand * 1.6).min(1.0), ((14.0 - wet) / 20.0).clamp(0.0, 1.0), trees.min(1.0)]
            })
        });
        let g = &h.green;
        let fall = (g.tilt.1 - 180.0).to_radians();
        let swell = |f: fn(&(f64, f64, f64, f64)) -> f64| g.swells.iter().map(f).sum::<f64>();
        Self {
            length,
            bend: std::array::from_fn(|i| line.at(share(i)).x),
            rise: std::array::from_fn(|i| height(share(i)) - height(0.0)),
            hazards,
            green: [
                g.size.0 / 5.0,
                g.size.1 / 5.0,
                g.tilt.0 * fall.sin(),
                g.tilt.0 * fall.cos(),
                swell(|s| s.0 * s.3) / 3.0,
                swell(|s| s.1 * s.3) / 3.0,
            ],
        }
    }

    fn mirrored(&self) -> Self {
        let mut m = self.clone();
        m.bend.iter_mut().for_each(|b| *b = -*b);
        m.hazards.iter_mut().for_each(|r| r.reverse());
        (m.green[2], m.green[4]) = (-m.green[2], -m.green[4]);
        m
    }

    /// 0 for the same plan. Below [`TWINS`] two holes play like copies.
    pub fn distance(&self, o: &Self) -> f64 {
        let one = |a: &Self, b: &Self| {
            let mean = |x: &[f64], y: &[f64], unit: f64| {
                x.iter().zip(y).map(|(p, q)| ((p - q).abs() / unit).min(2.0)).sum::<f64>() / x.len() as f64
            };
            let hazards: f64 = a
                .hazards
                .iter()
                .flatten()
                .flatten()
                .zip(b.hazards.iter().flatten().flatten())
                .map(|(p, q)| (p - q).abs())
                .sum::<f64>()
                / 40.0;
            ((a.length - b.length).abs() / 60.0).min(1.5)
                + mean(&a.bend, &b.bend, 18.0)
                + mean(&a.rise, &b.rise, 5.0)
                + hazards * 2.2
                + mean(&a.green, &b.green, 1.0) * 0.7
        };
        one(self, o).min(one(&self.mirrored(), o))
    }
}

/// Closer than this two holes are too much alike.
pub const TWINS: f64 = 0.62;

/// Pairs of holes that are too much alike: (course, hole, course, hole, distance), closest first.
pub fn twins(all: &[Course], limit: f64) -> Vec<(String, usize, String, usize, f64)> {
    let plans: Vec<_> =
        all.iter().flat_map(|c| c.holes.iter().enumerate().map(|(i, h)| (c.id.clone(), i + 1, h.par, Plan::new(h)))).collect();
    let mut out = Vec::new();
    for (i, a) in plans.iter().enumerate() {
        for b in plans[i + 1..].iter().filter(|b| b.2 == a.2) {
            let d = a.3.distance(&b.3);
            if d < limit {
                out.push((a.0.clone(), a.1, b.0.clone(), b.1, d));
            }
        }
    }
    out.sort_by(|a, b| a.4.total_cmp(&b.4));
    out
}
