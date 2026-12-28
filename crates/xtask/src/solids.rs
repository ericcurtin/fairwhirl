// SPDX-License-Identifier: Apache-2.0
//! What a ball cannot pass: every building, wall and rock of the courses as boxes, made from the
//! models. A ball needs no more than that, and the rules of the game then need no models.

use crate::{Result, phone::Model};
use fairwhirl_content::{course::file_name, courses, solids::GIVES_WAY};
use serde_json::Value;
use std::{collections::BTreeSet, fmt::Write, fs, path::Path};

const FILE: &str = "crates/content/data/solids.ron";
/// Houses that only packed courses put up.
const PACKED: [&str; 8] = ["clubhouse_links", "garage_a", "garage_b", "villa_a", "villa_b", "villa_c", "villa_d", "villa_e"];

type P3 = [f32; 3];

/// The corners of all faces, three for each. Leaves and glass do not count, plainer copies neither.
fn faces(name: &str, m: &Model) -> Vec<[P3; 3]> {
    let mut out = vec![];
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    for node in list(&m.json["nodes"]) {
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        if node["name"].as_str().is_some_and(|n| n.starts_with("lod") && n != "lod0") {
            continue;
        }
        let shift: Vec<f32> = list(&node["translation"]).iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
        for p in list(&m.json["meshes"][mesh as usize]["primitives"]) {
            let mat = p["material"].as_u64().map(|i| &m.json["materials"][i as usize]);
            // A ball in the court of a villa lies on the land, not on a box as high as the walls allow.
            let floor = |m: &Value| name.starts_with("villa_") && m["name"] == "tilefloor";
            if mat.is_some_and(|m| m["alphaMode"].is_string() && m["alphaMode"] != "OPAQUE" || floor(m)) {
                continue;
            }
            let part = |a: &Value| {
                let a = &m.json["accessors"][a.as_u64().unwrap_or(0) as usize];
                let v = &m.json["bufferViews"][a["bufferView"].as_u64().unwrap_or(0) as usize];
                let at = |x: &Value| x["byteOffset"].as_u64().unwrap_or(0) as usize;
                (
                    at(a) + at(v),
                    v["byteStride"].as_u64().map(|s| s as usize),
                    a["count"].as_u64().unwrap_or(0) as usize,
                    a.clone(),
                )
            };
            let (from, stride, n, _) = part(&p["attributes"]["POSITION"]);
            let number = |at: usize| f32::from_le_bytes(m.bin[at..at + 4].try_into().unwrap());
            let corner = |i: usize| -> P3 {
                std::array::from_fn(|k| number(from + i * stride.unwrap_or(12) + k * 4) + shift.get(k).copied().unwrap_or(0.0))
            };
            let corners: Vec<P3> = (0..n).map(corner).collect();
            let (from, _, n, a) = part(&p["indices"]);
            let index = |i: usize| match a["componentType"].as_u64() {
                Some(5125) => u32::from_le_bytes(m.bin[from + i * 4..from + i * 4 + 4].try_into().unwrap()) as usize,
                Some(5123) => u16::from_le_bytes(m.bin[from + i * 2..from + i * 2 + 2].try_into().unwrap()) as usize,
                _ => m.bin[from + i] as usize,
            };
            out.extend((0..n / 3).map(|i| [0, 1, 2].map(|k| corners[index(i * 3 + k)])));
        }
    }
    out
}

/// A cell of space: what of the model lies in it.
#[derive(Clone, Copy)]
struct Cell {
    lo: P3,
    hi: P3,
    state: State,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// Nothing is known of it. In the end that is the inside of a house.
    Dark,
    Skin,
    Air,
    /// Part of a box.
    Boxed,
}

/// Boxes that fill the model, from the lowest to the highest corner of each.
fn boxes(faces: &[[P3; 3]]) -> Vec<[P3; 2]> {
    let all = || faces.iter().flatten();
    let edge = |f: fn(f32, f32) -> f32, from: f32| -> P3 { std::array::from_fn(|k| all().fold(from, |a, p| f(a, p[k]))) };
    let (lo, hi) = (edge(f32::min, f32::MAX), edge(f32::max, f32::MIN));
    let long = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    let size = (long / 40.0).clamp(0.1, 0.8);
    // The ground is a side of the cells.
    let from: P3 = std::array::from_fn(|k| if k == 1 { ((lo[1] / size).floor() - 1.0) * size } else { lo[k] - size * 1.5 });
    let n: [usize; 3] = std::array::from_fn(|k| ((hi[k] - from[k]) / size).ceil() as usize + 2);
    let id = |c: [usize; 3]| (c[1] * n[2] + c[2]) * n[0] + c[0];
    let mut cells = vec![Cell { lo: [f32::MAX; 3], hi: [f32::MIN; 3], state: State::Dark }; n[0] * n[1] * n[2]];
    for [a, b, c] in faces {
        let side = |p: &P3, q: &P3| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
        let steps = (side(a, b).max(side(b, c)).max(side(c, a)) / (size * 0.4)).ceil().max(1.0) as usize;
        for i in 0..=steps {
            for j in 0..=steps - i {
                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                let p: P3 = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v);
                let cell = &mut cells[id(std::array::from_fn(|k| ((p[k] - from[k]) / size) as usize))];
                cell.state = State::Skin;
                for (k, v) in p.into_iter().enumerate() {
                    (cell.lo[k], cell.hi[k]) = (cell.lo[k].min(v), cell.hi[k].max(v));
                }
            }
        }
    }
    // Air comes in from the sides and from above. Below the ground is nothing but ground.
    let ground = (-from[1] / size).round() as usize;
    let mut open: Vec<[usize; 3]> = vec![[0, n[1] - 1, 0]];
    cells[id(open[0])].state = State::Air;
    while let Some(c) = open.pop() {
        for k in 0..3 {
            for up in [false, true] {
                let mut d = c;
                d[k] = if up { c[k] + 1 } else { c[k].wrapping_sub(1) };
                if d[k] < n[k] && d[1] >= ground && cells[id(d)].state == State::Dark {
                    cells[id(d)].state = State::Air;
                    open.push(d);
                }
            }
        }
    }
    for i in 0..ground {
        for c in (0..n[2]).flat_map(|z| (0..n[0]).map(move |x| [x, i, z])) {
            let below = i == 0 || cells[id([c[0], ground, c[2]])].state == State::Air;
            if cells[id(c)].state == State::Dark && below {
                cells[id(c)].state = State::Air;
            }
        }
    }
    // A hollow that nothing rolls out of is full, so no ball is caught on a roof.
    let mut drains = vec![false; cells.len()];
    let sides = [(0, 1), (0, usize::MAX), (2, 1), (2, usize::MAX), (1, 1)];
    let rim = |c: &[usize; 3]| c[0] == 0 || c[2] == 0 || c[0] == n[0] - 1 || c[2] == n[2] - 1 || c[1] <= ground;
    let every = (0..n[1]).flat_map(|y| (0..n[2]).flat_map(move |z| (0..n[0]).map(move |x| [x, y, z])));
    let mut open: Vec<[usize; 3]> = every.clone().filter(|c| rim(c) && cells[id(*c)].state == State::Air).collect();
    open.iter().for_each(|c| drains[id(*c)] = true);
    while let Some(c) = open.pop() {
        for (k, by) in sides {
            let mut d = c;
            d[k] = c[k].wrapping_add(by);
            if d[k] < n[k] && !drains[id(d)] && cells[id(d)].state == State::Air {
                drains[id(d)] = true;
                open.push(d);
            }
        }
    }
    for c in every.filter(|c| !drains[id(*c)] && cells[id(*c)].state == State::Air).collect::<Vec<_>>() {
        cells[id(c)].state = State::Dark;
    }
    let mut out = vec![];
    let full = |cells: &[Cell], a: [usize; 3], b: [usize; 3]| {
        let mut list = (a[1]..=b[1]).flat_map(|y| (a[2]..=b[2]).flat_map(move |z| (a[0]..=b[0]).map(move |x| [x, y, z])));
        list.all(|c| matches!(cells[id(c)].state, State::Dark | State::Skin))
    };
    let count = |a: [usize; 3], b: [usize; 3]| (0..3).map(|k| b[k] - a[k] + 1).product::<usize>();
    // The biggest boxes first, so a house is one box and not a pile of planks. Handles and sills do
    // not count.
    for least in [4000, 800, 200, 50, 12, 4] {
        for c in (0..n[1]).flat_map(|y| (0..n[2]).flat_map(move |z| (0..n[0]).map(move |x| [x, y, z]))) {
            if !full(&cells, c, c) {
                continue;
            }
            let grown = [[0, 2, 1], [2, 0, 1], [1, 0, 2], [1, 2, 0]].map(|order| {
                let mut b = c;
                for k in order {
                    while b[k] + 1 < n[k] {
                        let (mut a, mut d) = (c, b);
                        (a[k], d[k]) = (b[k] + 1, b[k] + 1);
                        if !full(&cells, a, d) {
                            break;
                        }
                        b[k] += 1;
                    }
                }
                b
            });
            let b = grown.into_iter().max_by_key(|b| count(c, *b)).unwrap();
            if count(c, b) < least {
                continue;
            }
            // A side ends where the model does and not with its cells, but no slit is left to the next box.
            let mut span = [[0.0; 3]; 2];
            for k in 0..3 {
                let layer = |at: usize| {
                    let (mut a, mut d) = (c, b);
                    (a[k], d[k]) = (at, at);
                    (a[1]..=d[1]).flat_map(move |y| (a[2]..=d[2]).flat_map(move |z| (a[0]..=d[0]).map(move |x| [x, y, z])))
                };
                let edge = |i: usize| from[k] + i as f32 * size;
                let skin = |i: &[usize; 3]| cells[id(*i)].state == State::Skin;
                let open = |at: usize| k == 1 && at < ground || layer(at).any(|i| cells[id(i)].state == State::Air);
                let air = |at: usize| at < n[k] && open(at);
                let (low, high) = (air(c[k].wrapping_sub(1)), air(b[k] + 1));
                span[0][k] =
                    layer(c[k]).map(|i| if low && skin(&i) { cells[id(i)].lo[k] } else { edge(c[k]) }).fold(f32::MAX, f32::min);
                span[1][k] = layer(b[k])
                    .map(|i| if high && skin(&i) { cells[id(i)].hi[k] } else { edge(b[k] + 1) })
                    .fold(f32::MIN, f32::max);
            }
            for i in (c[1]..=b[1]).flat_map(|y| (c[2]..=b[2]).flat_map(move |z| (c[0]..=b[0]).map(move |x| [x, y, z]))) {
                cells[id(i)].state = State::Boxed;
            }
            out.push(span);
        }
    }
    // Small steps from one box to the next would hold a ball: both are as high as the higher one.
    let touch = |a: &[P3; 2], b: &[P3; 2]| [0, 2].iter().all(|k| a[0][*k] < b[1][*k] + 0.05 && b[0][*k] < a[1][*k] + 0.05);
    for _ in 0..8 {
        for i in 0..out.len() {
            let a = out[i];
            let near = |b: &&[P3; 2]| b[1][1] > a[1][1] && b[1][1] < a[1][1] + 0.08 && touch(&a, b);
            out[i][1][1] = out.iter().filter(near).map(|b| b[1][1]).fold(a[1][1], f32::max);
        }
    }
    out
}

pub fn run(folder: &Path) -> Result {
    let courses = courses();
    let sites = courses.iter().flat_map(|c| &c.holes).flat_map(|h| &h.sites).map(|s| s.0.as_str());
    let names: BTreeSet<&str> = sites.chain(PACKED).collect();
    let mut text = String::from(
        "// SPDX-License-Identifier: Apache-2.0\n// Made from the models by `cargo xtask solids`: boxes in centimetres, lowest corner and highest corner.\n{\n",
    );
    for name in names.into_iter().filter(|n| !GIVES_WAY.contains(n)) {
        let file = ["village", "rocks", "props"].map(|d| folder.join(d).join(file_name(name)).with_extension("glb"));
        let file = file.iter().find(|f| f.exists()).ok_or_else(|| format!("no model for {name}"))?;
        let all = boxes(&faces(name, &Model::read(&fs::read(file)?)?));
        println!("{name}: {} boxes", all.len());
        writeln!(text, "    \"{name}\": [")?;
        for b in all {
            let [x, y, z, a, b, c] = std::array::from_fn(|i| (b[i / 3][i % 3] * 100.0).round() as i32);
            if a > x && b > y && c > z {
                writeln!(text, "        ({x}, {y}, {z}, {a}, {b}, {c}),")?;
            }
        }
        text += "    ],\n";
    }
    text += "}\n";
    println!("{} KB", text.len() / 1024);
    Ok(fs::write(FILE, text)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab from corner to corner.
    fn slab(lo: P3, hi: P3) -> Vec<[P3; 3]> {
        let at = |i: usize| -> P3 { std::array::from_fn(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] }) };
        [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]]
            .iter()
            .flat_map(|q| [[at(q[0]), at(q[1]), at(q[2])], [at(q[0]), at(q[2]), at(q[3])]])
            .collect()
    }

    #[test]
    fn a_house_is_full_and_a_gate_stays_open() {
        let house = boxes(&slab([-3.0, -1.0, -4.0], [3.0, 5.0, 4.0]));
        assert_eq!(house.len(), 1);
        assert!(
            house[0].iter().zip([[-3.0, -1.0, -4.0], [3.0, 5.0, 4.0]]).all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 0.01))
        );
        let mut gate = slab([-3.0, 0.0, -0.3], [-2.0, 4.0, 0.3]);
        gate.extend(slab([2.0, 0.0, -0.3], [3.0, 4.0, 0.3]));
        gate.extend(slab([-3.0, 3.0, -0.3], [3.0, 4.0, 0.3]));
        let inside = |p: P3| boxes(&gate).iter().any(|b| (0..3).all(|k| b[0][k] <= p[k] && p[k] <= b[1][k]));
        assert!(inside([2.5, 1.0, 0.0]) && inside([0.0, 3.5, 0.0]) && !inside([0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_trough_on_a_roof_is_full() {
        let mut tub = slab([-3.0, 0.0, -3.0], [3.0, 2.0, 3.0]);
        tub.extend(slab([-3.0, 2.0, -3.0], [3.0, 4.0, -2.5]));
        tub.extend(slab([-3.0, 2.0, 2.5], [3.0, 4.0, 3.0]));
        let inside = |f: &[[P3; 3]], p: P3| boxes(f).iter().any(|b| (0..3).all(|k| b[0][k] <= p[k] && p[k] <= b[1][k]));
        assert!(!inside(&tub, [0.0, 3.0, 0.0]), "it is open at both ends");
        tub.extend(slab([-3.0, 2.0, -3.0], [-2.5, 4.0, 3.0]));
        tub.extend(slab([2.5, 2.0, -3.0], [3.0, 4.0, 3.0]));
        assert!(inside(&tub, [0.0, 3.0, 0.0]));
    }
}
