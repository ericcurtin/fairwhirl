// SPDX-License-Identifier: Apache-2.0
//! Looks a folder over before it is packed.

use crate::{
    Folder,
    files::What,
    guess::{PIN, lengths, line},
    svg::Shape,
};
use fairwhirl_content::Kind;
use glam::DVec2;

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// These must be repaired.
    pub faults: Vec<String>,
    /// These are worth a look.
    pub notes: Vec<String>,
    /// One line for each hole.
    pub card: Vec<String>,
}

/// Whether the edge of a shape crosses itself, and where.
fn crossing(s: &Shape) -> Option<DVec2> {
    for r in &s.rings {
        let n = r.len();
        // Long outlines are looked at piece by piece, neighbours only.
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            for j in i + 2..n.min(i + 400) {
                if (j + 1) % n == i {
                    continue;
                }
                let (c, d) = (r[j], r[(j + 1) % n]);
                let side = |p: DVec2, q: DVec2, o: DVec2| (q - p).perp_dot(o - p);
                if side(a, b, c) * side(a, b, d) < -1e-9 && side(c, d, a) * side(c, d, b) < -1e-9 {
                    return Some(a);
                }
            }
        }
    }
    None
}

pub fn check(f: &Folder) -> Report {
    let mut r = Report { notes: f.drawing.notes.clone(), ..Report::default() };
    let a = &f.about;
    if a.id.is_empty() || !a.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        r.faults.push(format!("course.toml: the id \"{}\" may only have small letters, digits and -", a.id));
    }
    if a.name.trim().is_empty() {
        r.faults.push("course.toml: the course has no name".into());
    }
    if a.sources.is_empty() || a.sources.iter().any(|s| s.licence.trim().is_empty()) {
        r.faults.push("course.toml: every source needs a [[source]] with its licence".into());
    }
    let inner = &f.land.inner;
    if inner.step.max_element() > 1.01 {
        r.notes.push(format!("the inner heights are {:.1} m apart, 1 m or finer is wanted", inner.step.max_element()));
    }
    if (inner.step.x - inner.step.y).abs() > 1e-6 {
        r.faults.push("heights/heights.toml: inner must be as fine to the east as to the north".into());
    }
    if f.land.outer.is_none() {
        r.notes.push("there are no outer heights: the land ends at the edge of the property".into());
    }
    for s in &f.drawing.shapes {
        if let Some(p) = crossing(s) {
            r.notes.push(format!("{}: the edge of this {} crosses itself at ({:.0}, {:.0})", s.name, s.what.label(), p.x, p.y));
        }
    }
    let numbers: Vec<u32> = f.holes.holes.iter().map(|h| h.number).collect();
    let n = numbers.len() as u32;
    let whole = (n == 9 || n == 18) && numbers.iter().copied().eq(1..=n);
    if !whole {
        r.faults.push(format!("a course has the holes 1 to 18 or 1 to 9, this one has {numbers:?}"));
    }
    let mut index: Vec<u32> = f.holes.holes.iter().filter_map(|h| h.index).collect();
    index.sort();
    if whole && index != (1..=n).collect::<Vec<_>>() {
        r.faults.push(format!("the stroke indexes are not 1 to {n}, once each"));
    }
    let (mut par, mut long) = (0, 0.0);
    for h in &f.holes.holes {
        let mut bad = |s: String| r.faults.push(format!("hole {}: {s}", h.number));
        let Some(green) = h.green.map(DVec2::from) else {
            bad("it has no green".into());
            continue;
        };
        let Some(on) = f.drawing.at(What::Green, green) else {
            bad(format!("its green ({:.0}, {:.0}) is not on a green of the drawing", green.x, green.y));
            continue;
        };
        if h.tees.is_empty() {
            bad("it has no tee".into());
            continue;
        }
        for (i, t) in h.tees.iter().map(|t| DVec2::from(*t)).enumerate() {
            let name = ["back", "middle", "front"].get(i).copied().unwrap_or("extra");
            if f.drawing.at(What::Tee, t).is_none() {
                bad(format!("the {name} tee ({:.0}, {:.0}) is not on a tee of the drawing", t.x, t.y));
            }
            let steep = f.land.slope(t).length() * 100.0;
            if steep > 3.0 {
                r.notes.push(format!("hole {}: the {name} tee slopes {steep:.1} %", h.number));
            }
        }
        let mut bad = |s: String| r.faults.push(format!("hole {}: {s}", h.number));
        if h.tees.len() > 3 {
            bad("three tees are enough".into());
        }
        if h.pins.is_empty() {
            bad("it has no pin".into());
        }
        let mut steepest = 0.0f64;
        for (i, p) in h.pins.iter().map(|p| DVec2::from(*p)).enumerate() {
            let edge = on.distance(p);
            if edge > -1.0 {
                bad(format!("pin {} is {}", i + 1, if edge > 0.0 { "off the green" } else { "less than 1 m from the edge" }));
            }
            let steep = f.land.slope(p).length();
            steepest = steepest.max(steep);
            if steep > PIN {
                bad(format!("pin {} is on a slope of {:.1} %", i + 1, steep * 100.0));
            }
        }
        let l = lengths(h);
        let p = h.par.unwrap_or(0);
        let ok = match p {
            3 => 70.0..245.0,
            4 => 210.0..500.0,
            5 => 400.0..620.0,
            _ => {
                bad("par is 3, 4 or 5".into());
                continue;
            }
        };
        if !ok.contains(&l[0]) {
            r.notes.push(format!("hole {}: {:.0} m is odd for a par {p}", h.number, l[0]));
        }
        for v in h.via.iter().flatten().map(|v| DVec2::from(*v)) {
            let off = f.drawing.shapes.iter().filter(|s| s.what == What::Fairway).map(|s| s.distance(v)).fold(f64::MAX, f64::min);
            if off > 5.0 {
                r.notes.push(format!("hole {}: the line of play leaves the fairway at ({:.0}, {:.0})", h.number, v.x, v.y));
            }
        }
        let way = line(DVec2::from(h.tees[0]), h);
        if let Some(b) = f.drawing.shapes.iter().find(|s| s.what == What::Bounds)
            && let Some(p) = way.points.iter().find(|p| b.distance(**p) > -3.0)
        {
            r.faults.push(format!("hole {}: the line of play is out of bounds at ({:.0}, {:.0})", h.number, p.x, p.y));
        }
        if way.points.iter().any(|p| inner.within(*p) < 60.0) {
            r.notes.push(format!("hole {}: it comes nearer than 60 m to the edge of the property", h.number));
        }
        (par, long) = (par + p, long + l[0]);
        let shares =
            f.holes.holes.iter().filter(|o| o.number != h.number && o.green.is_some_and(|g| on.distance(g.into()) < 0.0));
        let shares: Vec<String> = shares.map(|o| o.number.to_string()).collect();
        r.card.push(format!(
            "{:2} {:20} par {p} index {:2}  {}  green {:4.0} m2, pins to {:.1} %{}",
            h.number,
            f.game.holes.iter().find(|s| s.number == h.number).map_or("", |s| &s.name),
            h.index.unwrap_or(0),
            l.iter().map(|v| format!("{v:4.0} m")).collect::<Vec<_>>().join(" "),
            on.area(),
            steepest * 100.0,
            if shares.is_empty() { String::new() } else { format!(", shared with {}", shares.join(" and ")) }
        ));
    }
    r.card.push(format!("   par {par}, {long:.0} m"));
    // A course may have par 3 holes only.
    let usual = if f.holes.holes.len() == 9 { 34..=37 } else { 68..=74 };
    if !usual.contains(&par) && f.holes.holes.iter().any(|h| h.par != Some(3)) {
        r.notes.push(format!("par {par} is unusual"));
    }
    for (what, name) in [(What::Green, "greens"), (What::Tee, "tees"), (What::Bunker, "bunkers")] {
        let on: Vec<DVec2> = f.plants.iter().map(|p| p.at).filter(|p| f.drawing.at(what, *p).is_some()).collect();
        if let Some(p) = on.first() {
            r.faults.push(format!("plants.csv: {} plants stand on {name}, the first at ({:.1}, {:.1})", on.len(), p.x, p.y));
        }
    }
    let mut strange: Vec<&str> = f.plants.iter().map(|p| p.kind.as_str()).filter(|k| Kind::named(k).is_none()).collect();
    strange.sort();
    strange.dedup();
    if !strange.is_empty() {
        r.faults.push(format!("plants.csv: no such plants: {}", strange.join(", ")));
    }
    for s in &f.game.holes {
        if s.tip.len() > 110 {
            r.notes.push(format!("hole {}: the tip is longer than 110 letters", s.number));
        }
    }
    r
}
