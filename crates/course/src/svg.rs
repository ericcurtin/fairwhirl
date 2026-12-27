// SPDX-License-Identifier: Apache-2.0
//! The drawing: closed shapes whose fill says what they are, in layers `Hole01` to `Hole18`,
//! `Hole98` for paths and `Hole99` for the rest. One millimetre is one metre.

use crate::files::{At, What};
use fairwhirl_content::shape::outline;
use glam::{DAffine2, DMat2, DVec2};
use std::{collections::BTreeMap, fmt::Write as _};

/// How far a flattened curve may be from the true one, metres.
const FINE: f64 = 0.02;

/// A shape on the property. Rings inside others are gaps.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub what: What,
    /// The number in the name of its layer.
    pub layer: Option<u32>,
    pub name: String,
    pub rings: Vec<Vec<DVec2>>,
}

impl Shape {
    /// Metres to its edge, less than 0 inside.
    pub fn distance(&self, p: DVec2) -> f64 {
        let (mut best, mut inside) = (f64::MAX, false);
        for r in &self.rings {
            let d = outline(r, p);
            best = best.min(d.abs());
            inside ^= d < 0.0;
        }
        if inside { -best } else { best }
    }
    pub fn area(&self) -> f64 {
        let one = |r: &Vec<DVec2>| (0..r.len()).map(|i| r[i].perp_dot(r[(i + 1) % r.len()])).sum::<f64>().abs() * 0.5;
        let all: Vec<f64> = self.rings.iter().map(one).collect();
        2.0 * all.iter().fold(0.0, |a: f64, b| a.max(*b)) - all.iter().sum::<f64>()
    }
    /// Middle of its outer ring.
    pub fn middle(&self) -> DVec2 {
        let Some(r) = self.rings.first() else { return DVec2::ZERO };
        let (mut sum, mut at) = (0.0, DVec2::ZERO);
        for i in 0..r.len() {
            let (a, b) = (r[i] - r[0], r[(i + 1) % r.len()] - r[0]);
            sum += a.perp_dot(b);
            at += (a + b) * a.perp_dot(b);
        }
        if sum.abs() < 1e-9 { r[0] } else { r[0] + at / (3.0 * sum) }
    }
    pub fn bounds(&self) -> (DVec2, DVec2) {
        self.rings.iter().flatten().fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
    /// What was left out, and why.
    pub notes: Vec<String>,
}

fn numbers(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        if matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        let (mut dot, mut any) = (false, false);
        while i < b.len() {
            match b[i] {
                b'0'..=b'9' => any = true,
                b'.' if !dot => dot = true,
                b'e' | b'E' if any && b.get(i + 1).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-')) => {
                    i += 1;
                }
                _ => break,
            }
            i += 1;
        }
        match s.get(start..i).and_then(|t| t.parse().ok()) {
            Some(v) if any => out.push(v),
            _ => i = start + 1,
        }
    }
    out
}

/// A length with its unit in millimetres.
fn length(s: &str) -> Option<f64> {
    let s = s.trim();
    let cut = s.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(s.len());
    let v: f64 = s[..cut].trim().parse().ok()?;
    Some(
        v * match &s[cut..] {
            "mm" => 1.0,
            "cm" => 10.0,
            "m" => 1000.0,
            "in" => 25.4,
            "pt" => 25.4 / 72.0,
            "" | "px" => 25.4 / 96.0,
            _ => return None,
        },
    )
}

fn transform(s: &str) -> DAffine2 {
    let mut all = DAffine2::IDENTITY;
    for part in s.split(')') {
        let Some((name, args)) = part.split_once('(') else { continue };
        let v = numbers(args);
        let a = |i: usize, or: f64| v.get(i).copied().unwrap_or(or);
        let spin = |deg: f64| DAffine2::from_angle(deg.to_radians());
        all *= match name.trim_matches(|c: char| c.is_whitespace() || c == ',') {
            "matrix" if v.len() == 6 => {
                DAffine2::from_mat2_translation(DMat2::from_cols_array(&[v[0], v[1], v[2], v[3]]), DVec2::new(v[4], v[5]))
            }
            "translate" => DAffine2::from_translation(DVec2::new(a(0, 0.0), a(1, 0.0))),
            "scale" => DAffine2::from_scale(DVec2::new(a(0, 1.0), a(1, a(0, 1.0)))),
            "rotate" => {
                let mid = DAffine2::from_translation(DVec2::new(a(1, 0.0), a(2, 0.0)));
                mid * spin(a(0, 0.0)) * mid.inverse()
            }
            "skewX" => DAffine2::from_mat2(DMat2::from_cols_array(&[1.0, 0.0, a(0, 0.0).to_radians().tan(), 1.0])),
            "skewY" => DAffine2::from_mat2(DMat2::from_cols_array(&[1.0, a(0, 0.0).to_radians().tan(), 0.0, 1.0])),
            _ => DAffine2::IDENTITY,
        };
    }
    all
}

/// The pen of a path. Points are put down where they belong on the property.
struct Pen<'a> {
    to: &'a DAffine2,
    rings: Vec<Vec<DVec2>>,
    ring: Vec<DVec2>,
}

impl Pen<'_> {
    fn point(&mut self, p: DVec2) {
        let q = self.to.transform_point2(p);
        if self.ring.last().is_none_or(|l| l.distance(q) > 1e-6) {
            self.ring.push(q);
        }
    }
    fn end(&mut self) {
        let mut r = std::mem::take(&mut self.ring);
        while r.len() > 1 && r[0].distance(r[r.len() - 1]) < 1e-6 {
            r.pop();
        }
        if r.len() > 2 {
            self.rings.push(r);
        }
    }
    fn curve(&mut self, a: DVec2, b: DVec2, c: DVec2, d: DVec2) {
        let v = |p: DVec2| self.to.transform_point2(p);
        let bend = (v(a) - v(b) * 2.0 + v(c)).length().max((v(b) - v(c) * 2.0 + v(d)).length()) * 6.0;
        let n = (bend / (8.0 * FINE)).sqrt().ceil().clamp(1.0, 400.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            self.point(a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t));
        }
    }
    /// An arc of an ellipse as the SVG standard describes it.
    fn arc(&mut self, from: DVec2, r: DVec2, turn: f64, large: bool, sweep: bool, to: DVec2) {
        let mut r = r.abs();
        if r.min_element() < 1e-9 || from.distance(to) < 1e-12 {
            return self.point(to);
        }
        let axis = DVec2::from_angle(turn.to_radians());
        let h = (from - to) * 0.5;
        let q = DVec2::new(h.dot(axis), axis.perp_dot(h));
        r *= (q / r).length().max(1.0);
        let (a, b) = (r.x * r.x * r.y * r.y, r.x * r.x * q.y * q.y + r.y * r.y * q.x * q.x);
        let k = ((a - b) / b).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
        let c = DVec2::new(k * r.x * q.y / r.y, -k * r.y * q.x / r.x);
        let mid = axis.rotate(c) + (from + to) * 0.5;
        let (s, e) = (((q - c) / r).to_angle(), ((-q - c) / r).to_angle());
        let mut way = e - s;
        if sweep && way < 0.0 {
            way += std::f64::consts::TAU;
        } else if !sweep && way > 0.0 {
            way -= std::f64::consts::TAU;
        }
        let big = r.max_element() * self.to.matrix2.x_axis.length();
        let n = (way.abs() / (8.0 * FINE / big.max(FINE)).sqrt()).ceil().clamp(1.0, 400.0) as usize;
        for i in 1..n {
            let t = DVec2::from_angle(s + way * i as f64 / n as f64) * r;
            self.point(mid + axis.rotate(t));
        }
        self.point(to);
    }
}

/// The rings of a path, and whether one of them was not closed.
fn path(d: &str, to: &DAffine2) -> Result<(Vec<Vec<DVec2>>, bool), String> {
    let mut pen = Pen { to, rings: vec![], ring: vec![] };
    let (mut at, mut start, mut last, mut open) = (DVec2::ZERO, DVec2::ZERO, None::<(u8, DVec2)>, false);
    let is = |c: char| "MmLlHhVvCcSsQqTtAaZz".contains(c);
    let cuts: Vec<usize> = d.char_indices().filter(|c| is(c.1)).map(|c| c.0).chain([d.len()]).collect();
    for w in cuts.windows(2) {
        let (cmd, args) = (d.as_bytes()[w[0]], &d[w[0] + 1..w[1]]);
        let (kind, rel) = (cmd.to_ascii_uppercase(), cmd.is_ascii_lowercase());
        // Flags of arcs may be written without a space.
        let v = if kind == b'A' { arcs(args) } else { numbers(args) };
        let need = match kind {
            b'Z' => 0,
            b'H' | b'V' => 1,
            b'M' | b'L' | b'T' => 2,
            b'S' | b'Q' => 4,
            b'C' => 6,
            _ => 7,
        };
        if need == 0 {
            pen.end();
            (at, last) = (start, None);
            continue;
        }
        if v.is_empty() || !v.len().is_multiple_of(need) {
            return Err(format!("the path has a part {} with {} numbers", cmd as char, v.len()));
        }
        for (i, n) in v.chunks_exact(need).enumerate() {
            let base = if rel { at } else { DVec2::ZERO };
            let p = |k: usize| base + DVec2::new(n[k], n[k + 1]);
            let (from, mut hold) = (at, None);
            // The handle on the other side of the last point.
            let mirror = |k: &[u8]| last.filter(|l| k.contains(&l.0)).map_or(from, |l| from * 2.0 - l.1);
            match kind {
                b'M' if i == 0 => {
                    open |= !pen.ring.is_empty();
                    pen.end();
                    (at, start) = (p(0), p(0));
                    pen.point(at);
                }
                b'M' | b'L' => at = p(0),
                b'H' => at.x = base.x + n[0],
                b'V' => at.y = base.y + n[0],
                b'C' => {
                    pen.curve(from, p(0), p(2), p(4));
                    (hold, at) = (Some((b'C', p(2))), p(4));
                }
                b'S' => {
                    pen.curve(from, mirror(b"C"), p(0), p(2));
                    (hold, at) = (Some((b'C', p(0))), p(2));
                }
                b'Q' | b'T' => {
                    let (h, e) = if kind == b'Q' { (p(0), p(2)) } else { (mirror(b"Q"), p(0)) };
                    pen.curve(from, from.lerp(h, 2.0 / 3.0), e.lerp(h, 2.0 / 3.0), e);
                    (hold, at) = (Some((b'Q', h)), e);
                }
                _ => {
                    pen.arc(from, DVec2::new(n[0], n[1]), n[2], n[3] != 0.0, n[4] != 0.0, p(5));
                    at = p(5);
                }
            }
            if pen.ring.is_empty() {
                pen.point(from);
            }
            pen.point(at);
            last = hold;
        }
    }
    open |= !pen.ring.is_empty();
    pen.end();
    Ok((pen.rings, open))
}

fn arcs(s: &str) -> Vec<f64> {
    let (mut out, mut rest) = (Vec::new(), s);
    while let Some(i) = rest.find(|c: char| c.is_ascii_digit() || "+-.".contains(c)) {
        rest = &rest[i..];
        let flag = matches!(out.len() % 7, 3 | 4);
        let end = if flag { 1 } else { (2..=rest.len()).take_while(|e| numbers(&rest[..*e]).len() == 1).last().unwrap_or(1) };
        out.extend(numbers(&rest[..end]));
        rest = &rest[end..];
    }
    out
}

/// The fill of an element, or that of the group around it, in small letters.
fn fill(n: roxmltree::Node) -> Option<String> {
    n.ancestors()
        .find_map(|n| {
            let style = n.attribute("style").and_then(|s| {
                s.split(';').filter_map(|p| p.split_once(':')).find(|p| p.0.trim() == "fill").map(|p| p.1.trim().to_string())
            });
            style.or_else(|| n.attribute("fill").map(|f| f.trim().to_string()))
        })
        .map(|f| {
            let f = f.to_ascii_lowercase();
            match f.strip_prefix('#') {
                Some(h) if h.len() == 3 => format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>()),
                _ => f,
            }
        })
}

fn label<'a>(n: &roxmltree::Node<'a, 'a>) -> &'a str {
    n.attributes().find(|a| a.name() == "label").map(|a| a.value()).or(n.attribute("id")).unwrap_or("")
}

/// Hole01 is 1, Hole99 is 99.
fn layer(n: roxmltree::Node) -> Option<u32> {
    n.ancestors().filter(|a| a.has_tag_name("g") || a.tag_name().name() == "g").find_map(|g| {
        let name = g.attributes().find(|a| a.name() == "label").map(|a| a.value()).or(g.attribute("id"))?;
        let digits: String =
            name.to_ascii_lowercase().strip_prefix("hole")?.trim_start().chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

/// Reads the drawing of a property of this size. `own` are fills the creator has named.
pub fn read(text: &str, size: At, own: &BTreeMap<String, String>) -> Result<Drawing, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).map_err(|e| format!("this is not a drawing: {e}"))?;
    let root = doc.root_element();
    let view = root.attribute("viewBox").map(numbers).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    let side = |name: &str, k: usize| root.attribute(name).and_then(length).or(view.as_ref().map(|v| v[k]));
    let (Some(w), Some(h)) = (side("width", 2), side("height", 3)) else {
        return Err("the drawing has no width and height".into());
    };
    if (w - size[0]).abs() > 0.5 || (h - size[1]).abs() > 0.5 {
        return Err(format!("the drawing is {w:.0} x {h:.0} mm, course.toml says {:.0} x {:.0} m", size[0], size[1]));
    }
    let px = 25.4 / 96.0;
    let (low, scale) = view.map_or((DVec2::ZERO, DVec2::splat(px)), |v| (DVec2::new(v[0], v[1]), DVec2::new(w / v[2], h / v[3])));
    let page = DAffine2::from_scale_angle_translation(DVec2::new(scale.x, -scale.y), 0.0, DVec2::new(-w, h) * 0.5)
        * DAffine2::from_translation(-low);
    let mut named: BTreeMap<String, What> = What::FILLS.iter().map(|(f, w)| (f.to_string(), *w)).collect();
    for (f, w) in own {
        let what = What::named(w).ok_or_else(|| format!("[colours] {f} = \"{w}\": there is no such ground"))?;
        named.insert(f.to_ascii_lowercase(), what);
    }
    let mut out = Drawing::default();
    let mut strange: BTreeMap<String, usize> = BTreeMap::new();
    let nodes = root.descendants().filter(|n| n.is_element());
    for n in nodes.filter(|n| !n.ancestors().any(|a| matches!(a.tag_name().name(), "defs" | "clipPath" | "symbol" | "mask"))) {
        let kind = n.tag_name().name();
        if !matches!(kind, "path" | "rect" | "circle" | "ellipse" | "polygon" | "polyline") {
            continue;
        }
        let name = label(&n).to_string();
        let Some(f) = fill(n).filter(|f| f != "none") else {
            if n.attribute("stroke").is_some() || n.attribute("style").is_some_and(|s| s.contains("stroke:")) {
                out.notes.push(format!("{name}: only a line without a fill, left out"));
            }
            continue;
        };
        let Some(what) = named.get(&f) else {
            *strange.entry(f).or_default() += 1;
            continue;
        };
        let around: Vec<_> = n.ancestors().filter(|a| *a != root).filter_map(|a| a.attribute("transform")).collect();
        let to = around.iter().rev().fold(page, |t, s| t * transform(s));
        let num = |k: &str| n.attribute(k).and_then(|v| numbers(v).first().copied()).unwrap_or(0.0);
        let round = |c: DVec2, r: DVec2| {
            let (a, b) = (c - DVec2::X * r.x, c + DVec2::X * r.x);
            format!("M{} {}A{} {} 0 1 1 {} {}A{} {} 0 1 1 {} {}Z", a.x, a.y, r.x, r.y, b.x, b.y, r.x, r.y, a.x, a.y)
        };
        let d = match kind {
            "path" => n.attribute("d").unwrap_or("").to_string(),
            "rect" => {
                let (x, y, w, h) = (num("x"), num("y"), num("width"), num("height"));
                format!("M{x} {y}h{w}v{h}h{}Z", -w)
            }
            "circle" => round(DVec2::new(num("cx"), num("cy")), DVec2::splat(num("r"))),
            "ellipse" => round(DVec2::new(num("cx"), num("cy")), DVec2::new(num("rx"), num("ry"))),
            _ => format!("M{}Z", n.attribute("points").unwrap_or("")),
        };
        let (rings, open) = path(&d, &to).map_err(|e| format!("{name}: {e}"))?;
        if open {
            out.notes.push(format!("{name}: the {} was not closed, closed with a straight line", what.label()));
        }
        let s = Shape { what: *what, layer: layer(n), name, rings };
        if s.rings.is_empty() || s.area() < 0.5 {
            out.notes.push(format!("{}: a {} of nearly no size, left out", s.name, what.label()));
            continue;
        }
        if s.name == What::Bounds.label() {
            out.shapes.push(Shape { what: What::Bounds, ..s.clone() });
        }
        out.shapes.push(s);
    }
    for (f, n) in strange {
        out.notes.push(format!("{n} shapes with the fill {f} left out: name it under [colours] in course.toml to use them"));
    }
    if out.shapes.is_empty() {
        return Err("there is no shape with a known fill in the drawing".into());
    }
    Ok(out)
}

/// Writes shapes as a drawing, the holes in layers and what lies on top last.
pub fn write(shapes: &[Shape], size: At) -> String {
    let [w, h] = size;
    let mut t = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n"
    );
    let mut layers: Vec<u32> = shapes.iter().map(|s| s.layer.unwrap_or(99)).collect();
    layers.sort();
    layers.dedup();
    // The rest lies below, then paths, then the holes.
    layers.sort_by_key(|l| (*l < 99, *l < 98, *l));
    for l in layers {
        writeln!(t, "<g inkscape:groupmode=\"layer\" inkscape:label=\"Hole{l:02}\" id=\"Hole{l:02}\">").ok();
        let mut all: Vec<&Shape> = shapes.iter().filter(|s| s.layer.unwrap_or(99) == l).collect();
        all.sort_by_key(|s| s.what);
        for s in all {
            let mut d = String::new();
            for r in &s.rings {
                for (i, p) in r.iter().enumerate() {
                    write!(d, "{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, p.x + w * 0.5, h * 0.5 - p.y).ok();
                }
                d.push('Z');
            }
            writeln!(t, "<path id=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" d=\"{d}\"/>", s.name, s.what.fill()).ok();
        }
        t.push_str("</g>\n");
    }
    t.push_str("</svg>\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(body: &str) -> Shape {
        let t = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200mm\" height=\"100mm\" viewBox=\"0 0 200 100\">{body}</svg>"
        );
        read(&t, [200.0, 100.0], &BTreeMap::new()).unwrap().shapes.remove(0)
    }

    #[test]
    fn shapes_lie_where_they_were_drawn() {
        let s = one("<g id=\"Hole07\"><rect x=\"110\" y=\"20\" width=\"20\" height=\"10\" fill=\"#BCE5A4\"/></g>");
        assert_eq!((s.what, s.layer), (What::Green, Some(7)));
        assert!((s.middle() - DVec2::new(20.0, 25.0)).length() < 1e-9 && (s.area() - 200.0).abs() < 1e-9);
        assert!((s.distance(DVec2::new(20.0, 25.0)) + 5.0).abs() < 1e-9);
        let s =
            one("<g transform=\"translate(100 50) rotate(90)\"><path style=\"fill:#43e561\" d=\"m 0,0 h 30 v 10 h -30 z\"/></g>");
        assert!((s.middle() - DVec2::new(-5.0, -15.0)).length() < 1e-9, "{}", s.middle());
    }

    #[test]
    fn curves_arcs_and_gaps() {
        let s = one("<circle cx=\"100\" cy=\"50\" r=\"20\" fill=\"#e5e5aa\"/>");
        assert!((s.area() - 1256.6).abs() < 3.0 && s.middle().length() < 0.01, "{}", s.area());
        let s = one("<path fill=\"#0000c0\" d=\"M80 50a20 20 0 1140 0 20 20 0 11-40 0zM90 40h20v20h-20z\"/>");
        assert_eq!(s.rings.len(), 2);
        assert!(s.distance(DVec2::ZERO) > 9.9 && s.distance(DVec2::new(15.0, 0.0)) < 0.0);
        let s = one("<path fill=\"#0000c0\" d=\"M80 50C80 39 89 30 100 30S120 39 120 50 111 70 100 70 80 61 80 50\"/>");
        assert!((s.area() - 1256.0).abs() < 8.0, "{}", s.area());
    }

    #[test]
    fn what_is_written_is_read_again() {
        let ring = vec![DVec2::new(-50.0, 10.0), DVec2::new(20.25, 11.5), DVec2::new(3.0, 40.0)];
        let all: Vec<Shape> = [(What::Water, 99), (What::Tee, 3), (What::Fairway, 3), (What::Path, 98)]
            .map(|(what, l)| Shape { what, layer: Some(l), name: format!("{}-{l}", what.label()), rings: vec![ring.clone()] })
            .into();
        let got = read(&write(&all, [200.0, 100.0]), [200.0, 100.0], &BTreeMap::new()).unwrap();
        assert!(got.notes.is_empty() && got.shapes.len() == 4);
        assert_eq!(got.shapes.iter().map(|s| s.what).collect::<Vec<_>>(), [What::Water, What::Path, What::Fairway, What::Tee]);
        assert!(got.shapes.iter().all(|s| s.rings[0].iter().zip(&ring).all(|(a, b)| a.distance(*b) < 0.01)));
    }

    #[test]
    fn faults_are_told_in_plain_words() {
        let t = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"300mm\" height=\"100mm\"/>";
        assert!(read(t, [200.0, 100.0], &BTreeMap::new()).unwrap_err().contains("the drawing is 300 x 100 mm"));
        assert!(read("no", [1.0, 1.0], &BTreeMap::new()).unwrap_err().starts_with("this is not a drawing"));
    }
}
