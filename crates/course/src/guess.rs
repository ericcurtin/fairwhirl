// SPDX-License-Identifier: Apache-2.0
//! Fills in what `holes.toml` leaves out. What stands there is never changed: to have something
//! guessed again its line is taken out.

use crate::{
    Folder,
    files::{Hole, Water, What},
    svg::Shape,
};
use fairwhirl_content::shape::Line;
use glam::DVec2;

/// Shorter is a par 3, longer a par 5, metres.
const PARS: (f64, f64) = (225.0, 430.0);
/// Steepest place for a pin, metres per metre.
pub const PIN: f64 = 0.045;

/// The line of play: tee, the points on the way, green.
pub fn line(tee: DVec2, h: &Hole) -> Line {
    let via = h.via.iter().flatten().map(|p| DVec2::from(*p));
    let all: Vec<_> = [tee].into_iter().chain(via).chain(h.green.map(DVec2::from)).map(|p| (p, 0.0)).collect();
    Line::new(&all)
}

/// Metres from each tee over the points on the way to the middle of the green. For a shorter tee
/// the points behind it do not count.
pub fn lengths(h: &Hole) -> Vec<f64> {
    let Some(back) = h.tees.first() else { return vec![] };
    let all = line(DVec2::from(*back), h);
    h.tees.iter().map(|t| all.length() - all.near(DVec2::from(*t)).along).collect()
}

/// The place furthest from the edge.
fn heart(s: &Shape) -> DVec2 {
    let (low, high) = s.bounds();
    let mid = s.middle();
    let step = ((high - low).max_element() / 24.0).max(0.4);
    let n = ((high - low) / step).ceil();
    let n = (n.x as i32, n.y as i32);
    let all = (0..=n.0).flat_map(|i| (0..=n.1).map(move |j| (i, j))).map(|(i, j)| low + DVec2::new(i as f64, j as f64) * step);
    all.chain([mid]).min_by(|a, b| s.distance(*a).total_cmp(&s.distance(*b))).unwrap_or(mid)
}

/// The middle of the fairways between tee and green with half the width, every 20 m.
fn middle(ways: &[&Shape], tee: DVec2, green: DVec2) -> Vec<(DVec2, f64)> {
    let ahead = (green - tee).normalize_or(DVec2::Y);
    let long = tee.distance(green);
    let inside = |p: DVec2| ways.iter().any(|w| w.distance(p) < 0.0);
    let (mut out, mut last): (Vec<(DVec2, f64)>, f64) = (vec![], 0.0);
    for i in 1..(long / 20.0) as usize {
        let at = tee + ahead * i as f64 * 20.0;
        // Pieces of the slice that are fairway.
        let (mut cuts, mut from) = (vec![], None);
        for k in -90..=91 {
            let x = k as f64 * 2.0;
            match (inside(at + ahead.perp() * x) && k < 91, from) {
                (true, None) => from = Some(x),
                (false, Some(a)) => {
                    cuts.push((a, x - 2.0));
                    from = None;
                }
                _ => {}
            }
        }
        let near = |c: &(f64, f64)| ((c.0 + c.1) * 0.5 - last).abs();
        let Some(c) = cuts.into_iter().filter(|c| c.1 - c.0 > 5.0).min_by(|a, b| near(a).total_cmp(&near(b))) else { continue };
        last = (c.0 + c.1) * 0.5;
        out.push((at + ahead.perp() * last, (c.1 - c.0) * 0.5 + 1.0));
    }
    out
}

/// Only the points where the line bends by more than `by` metres.
fn bends(p: &[DVec2], by: f64) -> Vec<DVec2> {
    let (Some(a), Some(b)) = (p.first(), p.last()) else { return vec![] };
    let off = |q: &DVec2| (*b - *a).normalize_or_zero().perp_dot(*q - *a).abs();
    let far = p.iter().enumerate().max_by(|x, y| off(x.1).total_cmp(&off(y.1)));
    match far {
        Some((i, q)) if off(q) > by && i > 0 && i + 1 < p.len() => {
            let mut out = bends(&p[..=i], by);
            out.push(*q);
            out.extend(bends(&p[i..], by));
            out
        }
        _ => vec![],
    }
}

/// Four places far from each other, away from the edge and not steep.
fn pins(f: &Folder, s: &Shape, h: &Hole, others: &[DVec2]) -> Vec<[f64; 2]> {
    let own = h.green.map(DVec2::from).unwrap_or(s.middle());
    let (low, high) = s.bounds();
    let n = (high - low).ceil();
    let n = (n.x as i32, n.y as i32);
    let places: Vec<(DVec2, f64, f64)> = (0..=n.0)
        .flat_map(|i| (0..=n.1).map(move |j| low + DVec2::new(i as f64, j as f64)))
        // On a green of two holes each has its half.
        .filter(|p| others.iter().all(|o| o.distance(*p) >= own.distance(*p) - 1e-6) && own.distance(*p) < 30.0)
        .map(|p| (p, -s.distance(p), f.land.slope(p).length()))
        .collect();
    for (edge, steep) in [(3.5, 0.03), (3.0, 0.04), (2.0, PIN), (1.0, 1.0)] {
        let good: Vec<DVec2> = places.iter().filter(|p| p.1 > edge && p.2 < steep).map(|p| p.0).collect();
        if good.len() < 12 {
            continue;
        }
        let mut out: Vec<DVec2> = vec![];
        while out.len() < 4 {
            let room = |p: &DVec2| out.iter().map(|o| o.distance(*p)).fold(own.distance(*p), f64::min);
            let Some(best) = good.iter().max_by(|a, b| room(a).total_cmp(&room(b))) else { break };
            out.push(*best);
        }
        return out.iter().map(|p| p.to_array()).collect();
    }
    vec![own.to_array()]
}

fn round(p: DVec2) -> [f64; 2] {
    [(p.x * 10.0).round() / 10.0, (p.y * 10.0).round() / 10.0]
}

/// Fills in the holes and waters of a folder. Tells what was guessed and what could not be.
pub fn fill(f: &mut Folder) -> Vec<String> {
    let mut said = vec![];
    let drawn = f.drawing.shapes.iter().filter_map(|s| s.layer).filter(|l| *l <= 18).max().unwrap_or(0);
    for n in 1..=drawn {
        if !f.holes.holes.iter().any(|h| h.number == n) {
            f.holes.holes.push(Hole { number: n, ..Hole::default() });
        }
    }
    f.holes.holes.sort_by_key(|h| h.number);
    for i in 0..f.holes.holes.len() {
        let mut h = f.holes.holes[i].clone();
        let of =
            |what: What| f.drawing.shapes.iter().filter(move |s| s.what == what && s.layer == Some(h.number)).collect::<Vec<_>>();
        let mut told: Vec<&str> = vec![];
        if h.green.is_none() {
            h.green = of(What::Green).into_iter().max_by(|a, b| a.area().total_cmp(&b.area())).map(|s| round(s.middle()));
            told.extend(h.green.map(|_| "green"));
        }
        let Some(green) = h.green.map(DVec2::from) else {
            said.push(format!("hole {}: no green in the layer Hole{:02}, and none in holes.toml", h.number, h.number));
            continue;
        };
        if h.tees.is_empty() {
            let mut all: Vec<DVec2> = of(What::Tee).into_iter().map(heart).collect();
            all.sort_by(|a, b| b.distance(green).total_cmp(&a.distance(green)));
            if all.len() > 3 {
                let half = (all[0].distance(green) + all[all.len() - 1].distance(green)) * 0.5;
                let near = |t: &&DVec2| (t.distance(green) - half).abs();
                let mid = all[1..all.len() - 1].iter().min_by(|a, b| near(a).total_cmp(&near(b))).copied();
                all = [Some(all[0]), mid, all.last().copied()].into_iter().flatten().collect();
            }
            h.tees = all.into_iter().map(round).collect();
            told.push("tees");
        }
        let Some(tee) = h.tees.first().map(|t| DVec2::from(*t)) else {
            said.push(format!("hole {}: no tee in the layer Hole{:02}, and none in holes.toml", h.number, h.number));
            continue;
        };
        let ways = of(What::Fairway);
        // Fairways of several holes may be one shape in another layer.
        let any: Vec<&Shape> = f.drawing.shapes.iter().filter(|s| s.what == What::Fairway).collect();
        let mid = middle(if ways.is_empty() { &any } else { &ways }, tee, green);
        if h.via.is_none() {
            let line: Vec<DVec2> = [tee].into_iter().chain(mid.iter().map(|m| m.0)).chain([green]).collect();
            let long = tee.distance(green) > PARS.0;
            h.via = Some(if long { bends(&line, 7.0).into_iter().map(round).collect() } else { vec![] });
            told.push("via");
        }
        if h.fairway.is_none() {
            let every = mid.iter().step_by(2).chain(mid.last().filter(|_| mid.len().is_multiple_of(2)));
            let tidy = |v: f64| (v * 10.0).round() / 10.0;
            h.fairway = Some(every.map(|(p, w)| [tidy(p.x), tidy(p.y), tidy(*w)]).collect());
        }
        let long = lengths(&h).first().copied().unwrap_or(0.0);
        if h.par.is_none() {
            h.par = Some(if long < PARS.0 {
                3
            } else if long < PARS.1 {
                4
            } else {
                5
            });
            told.push("par");
        }
        if h.pins.is_empty() {
            let others: Vec<DVec2> =
                f.holes.holes.iter().filter(|o| o.number != h.number).filter_map(|o| o.green.map(DVec2::from)).collect();
            if let Some(s) = f.drawing.at(What::Green, green) {
                h.pins = pins(f, s, &h, &others).into_iter().map(|p| round(p.into())).collect();
                told.push("pins");
            }
        }
        if !told.is_empty() {
            said.push(format!("hole {}: guessed {}", h.number, told.join(", ")));
        }
        f.holes.holes[i] = h;
    }
    index(&mut f.holes.holes, &mut said);
    waters(f, &mut said);
    said
}

/// Long holes for their par are hard. Odd numbers go to the first nine, where there is a second one.
fn index(holes: &mut [Hole], said: &mut Vec<String>) {
    if holes.iter().all(|h| h.index.is_some()) {
        return;
    }
    let hard = |h: &Hole| {
        let usual = [150.0, 350.0, 480.0][(h.par.unwrap_or(4).clamp(3, 5) - 3) as usize];
        lengths(h).first().copied().unwrap_or(0.0) / usual
    };
    let step = if holes.iter().any(|h| h.number > 9) { 2 } else { 1 };
    for (nine, first) in [(1..=9, 1), (10..=18, 2)] {
        let mut free: Vec<u32> = (0..9).map(|i| first + i * step).filter(|n| holes.iter().all(|h| h.index != Some(*n))).collect();
        let mut open: Vec<usize> =
            (0..holes.len()).filter(|i| nine.contains(&holes[*i].number) && holes[*i].index.is_none()).collect();
        open.sort_by(|a, b| hard(&holes[*b]).total_cmp(&hard(&holes[*a])));
        for i in open {
            if !free.is_empty() {
                holes[i].index = Some(free.remove(0));
            }
        }
    }
    said.push("stroke index guessed from the lengths: set it by hand".into());
}

/// Water at height 0 is the sea. Ponds stand a hand below their lowest bank.
fn waters(f: &mut Folder, said: &mut Vec<String>) {
    for s in f.drawing.shapes.iter().filter(|s| s.what == What::Water) {
        if f.holes.waters.iter().any(|w| s.distance(DVec2::from(w.at)) < 0.0) {
            continue;
        }
        let at = heart(s);
        let bank = s.rings.iter().flatten().map(|p| f.land.height(*p)).fold(f64::MAX, f64::min);
        let level = if bank < 0.6 && f.land.height(at) < 0.3 { 0.0 } else { ((bank - 0.2) * 100.0).round() / 100.0 };
        said.push(format!("water {} at ({:.0}, {:.0}): level {level} m guessed", s.name, at.x, at.y));
        f.holes.waters.push(Water { at: round(at), level });
    }
}
