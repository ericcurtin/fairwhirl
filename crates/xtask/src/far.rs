// SPDX-License-Identifier: Apache-2.0
//! Plainer shapes for far away. A corner costs a phone as much as ten dots, and a house of eight
//! thousand corners may be sixty dots high. So a model brings plainer copies of itself, and each is
//! only shown where its surface is off by less than a third of a dot (`detail.rs` in the game).

use crate::{
    Result,
    join::{self, Paint},
    phone::{Model, Piece},
};
use meshopt::{SimplifyOptions, VertexDataAdapter, simplify};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How far the surface of a copy may move in millimetres. The coarser ones are one piece altogether.
pub const NEAR: &[u32] = &[3, 10];
pub const FAR: &[u32] = &[30, 80, 160, 320, 640];

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// Where a face looks to.
fn way([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let (u, v) = (sub(b, a), sub(c, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    n.map(|x| x / dot(n, n).sqrt().max(1e-12))
}

/// How far a point is from a face, squared.
fn away(p: [f32; 3], [a, b, c]: [[f32; 3]; 3]) -> f32 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let (bp, cp) = (sub(p, b), sub(p, c));
    let (d3, d4, d5, d6) = (dot(ab, bp), dot(ac, bp), dot(ab, cp), dot(ac, cp));
    let (va, vb, vc) = (d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2);
    let share = |n: f32, d: f32| if d.abs() > 1e-20 { (n / d).clamp(0.0, 1.0) } else { 0.0 };
    let (v, w) = if d1 <= 0.0 && d2 <= 0.0 {
        (0.0, 0.0)
    } else if d3 >= 0.0 && d4 <= d3 {
        (1.0, 0.0)
    } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        (share(d1, d1 - d3), 0.0)
    } else if d6 >= 0.0 && d5 <= d6 {
        (0.0, 1.0)
    } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        (0.0, share(d2, d2 - d6))
    } else if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let w = share(d4 - d3, (d4 - d3) + (d5 - d6));
        (1.0 - w, w)
    } else {
        let all = va + vb + vc;
        (share(vb, all), share(vc, all))
    };
    let q = std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w);
    dot(sub(p, q), sub(p, q))
}

/// The faces that are left when the surface may move so many metres. The errors that the library tells
/// are wrong for thin things such as sails, so what it makes is measured: every corner has to lie
/// that near to a face of its colour that looks its way. All of them when nothing passes.
fn fewer(p: &Piece, off: f32) -> Vec<usize> {
    // Corners at the same place are one when they look alike, so the edge of a colour stays where it is.
    // A picture keeps all of its seams.
    let (mut place, mut at, mut of) = (BTreeMap::new(), vec![], Vec::<Vec<usize>>::new());
    let hue = |i: usize| -> Vec<u8> { p.colour.get(i).into_iter().flatten().map(|c| c >> 5).collect() };
    let one: Vec<u32> = (p.at.iter().enumerate())
        .map(|(i, v)| {
            let n = *place.entry((v.map(f32::to_bits), hue(i), if p.painted { i } else { 0 })).or_insert_with(|| {
                at.push(*v);
                of.push(vec![]);
                at.len() - 1
            });
            of[n].push(i);
            n as u32
        })
        .collect();
    let index: Vec<u32> = p.index.iter().map(|i| one[*i]).collect();
    let bytes: Vec<u8> = at.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    let Ok(corners) = VertexDataAdapter::new(&bytes, 12, 0) else { return p.index.clone() };
    // Dots of a colour that are as small as what may be off have none.
    let specks = small(&index, &at, off, false);
    let tiny = small(&index, &at, off, true);
    let index: Vec<u32> = index.chunks_exact(3).filter(|t| !tiny[t[0] as usize]).flatten().copied().collect();
    if index.is_empty() {
        return vec![];
    }
    let hues: Vec<Vec<u8>> = of.iter().map(|o| hue(o[0])).collect();
    let mut asked: Vec<usize> = p.index.iter().copied().filter(|i| !tiny[one[*i] as usize]).collect();
    asked.sort();
    asked.dedup();
    let fits = |few: &[u32]| {
        let faces: Vec<_> = few
            .chunks_exact(3)
            .map(|t| {
                let f = [0, 1, 2].map(|k| at[t[k] as usize]);
                (f, way(f), &hues[t[0] as usize])
            })
            .collect();
        let near = |i: usize, off: f32| {
            let (v, n, own, speck) = (p.at[i], p.up[i], &hues[one[i] as usize], specks[one[i] as usize]);
            // The side of a thin rod may become its edge, but a front never its back.
            faces.iter().any(|(f, to, h)| (speck || *h == own) && dot(*to, n) > -0.3 && away(v, *f) <= off * off)
        };
        let odd: Vec<_> = asked.iter().filter(|i| !near(**i, off)).collect();
        odd.len() * 100 <= asked.len() && odd.iter().all(|i| near(**i, off * 2.0))
    };
    let tries = [1.0, 0.6, 0.35, 0.2, 0.1].map(|k| simplify(&index, &corners, 0, off * k, SimplifyOptions::ErrorAbsolute, None));
    let few = tries.into_iter().find(|few| fits(few)).unwrap_or(index);
    let mut out = vec![];
    for t in few.chunks_exact(3) {
        // Of the corners there each face takes the one that looks its way.
        let n = way([0, 1, 2].map(|k| at[t[k] as usize]));
        let best = |i: &u32| of[*i as usize].iter().copied().max_by(|a, b| dot(p.up[*a], n).total_cmp(&dot(p.up[*b], n)));
        out.extend(t.iter().filter_map(best));
    }
    out
}

/// Corners of patches that are smaller altogether than what may be off, or of whole things, where a
/// patch hangs on to the next one.
fn small(index: &[u32], at: &[[f32; 3]], off: f32, things: bool) -> Vec<bool> {
    let mut same = BTreeMap::new();
    let mut up: Vec<usize> =
        (0..at.len()).map(|i| if things { *same.entry(at[i].map(f32::to_bits)).or_insert(i) } else { i }).collect();
    fn top(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    for t in index.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| top(&mut up, t[k] as usize));
        (up[b], up[c]) = (a, a);
        up[a] = a;
    }
    let mut size = BTreeMap::<usize, ([f32; 3], [f32; 3])>::new();
    let tops: Vec<usize> = (0..at.len()).map(|i| top(&mut up, i)).collect();
    for (t, v) in tops.iter().zip(at) {
        let s = size.entry(*t).or_insert((*v, *v));
        *s = (std::array::from_fn(|k| s.0[k].min(v[k])), std::array::from_fn(|k| s.1[k].max(v[k])));
    }
    tops.iter().map(|t| dot(sub(size[t].1, size[t].0), sub(size[t].1, size[t].0)) < off * off).collect()
}

fn corners(m: &Model) -> u64 {
    let parts = m.json["meshes"].as_array().into_iter().flatten().filter_map(|m| m["primitives"].as_array()).flatten();
    parts.filter_map(|p| m.json["accessors"][p["attributes"]["POSITION"].as_u64()? as usize]["count"].as_u64()).sum()
}

/// Copies of a model with how far each is off in millimetres, as one piece if they are to be `joined`.
pub fn copies(m: &Model, paints: &BTreeMap<u64, Paint>, shine: &str, offs: &[u32], joined: bool) -> Result<Vec<(u32, Model)>> {
    let make = |off: &u32| {
        let mut copy = if joined { join::whole(m, paints, shine)? } else { Model { json: m.json.clone(), bin: m.bin.clone() } };
        copy.rebuild(|p| fewer(p, *off as f32 / 1000.0))?;
        copy.gather();
        Ok((*off, copy))
    };
    offs.iter().map(make).collect()
}

/// Puts those into the file of the finished model that save at least a third of the one before. The
/// others are not worth their memory.
pub fn put_all(m: &mut Model, copies: Vec<(u32, Model)>) {
    let mut last = corners(m);
    for (off, copy) in copies {
        let n = corners(&copy);
        if n * 3 < last * 2 {
            last = n;
            put(m, off, copy);
        }
    }
}

/// Puts a copy into the file of its model, beside the scene, so that only the game finds it.
fn put(m: &mut Model, off: u32, copy: Model) {
    let count = |m: &Model, k: &str| m.json[k].as_array().map_or(0, Vec::len);
    let shift = |v: &mut Value, by: usize| {
        if let Some(n) = v.as_u64() {
            *v = json!(n as usize + by);
        }
    };
    m.bin.resize(m.bin.len().next_multiple_of(4), 0);
    let kinds = ["bufferViews", "accessors", "samplers", "images", "textures", "materials", "meshes", "nodes"];
    let [views, lists, samplers, images, textures, materials, meshes, nodes] = kinds.map(|k| count(m, k));
    let start = m.bin.len();
    let mut j = copy.json;
    for v in j["bufferViews"].as_array_mut().into_iter().flatten() {
        v["byteOffset"] = json!(v["byteOffset"].as_u64().unwrap_or(0) as usize + start);
    }
    j["accessors"].as_array_mut().into_iter().flatten().for_each(|a| shift(&mut a["bufferView"], views));
    for t in j["textures"].as_array_mut().into_iter().flatten() {
        shift(&mut t["source"], images);
        if t.get("sampler").is_some() {
            shift(&mut t["sampler"], samplers);
        }
    }
    for mat in j["materials"].as_array_mut().into_iter().flatten() {
        pictures(mat, &mut |i| shift(i, textures));
    }
    for p in j["meshes"].as_array_mut().into_iter().flatten().flat_map(|m| m["primitives"].as_array_mut()).flatten() {
        shift(&mut p["indices"], lists);
        p["attributes"].as_object_mut().into_iter().flatten().for_each(|(_, a)| shift(a, lists));
        if p.get("material").is_some() {
            shift(&mut p["material"], materials);
        }
    }
    let roots: Vec<_> = j["scenes"][0]["nodes"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
    for n in j["nodes"].as_array_mut().into_iter().flatten() {
        if n.get("mesh").is_some() {
            shift(&mut n["mesh"], meshes);
        }
        n.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten().for_each(|c| shift(c, nodes));
    }
    for k in kinds {
        let more = j[k].as_array().cloned().unwrap_or_default();
        if !more.is_empty() {
            match m.json[k].as_array_mut() {
                Some(all) => all.extend(more),
                None => m.json[k] = json!(more),
            }
        }
    }
    let children: Vec<_> = roots.iter().map(|n| *n as usize + nodes).collect();
    if let Some(all) = m.json["nodes"].as_array_mut() {
        all.push(json!({ "name": format!("off_{off}"), "children": children }));
    }
    m.bin.extend(copy.bin);
    m.json["buffers"] = json!([{ "byteLength": m.bin.len() }]);
}

/// Every place in a material that names a picture.
fn pictures(v: &mut Value, change: &mut impl FnMut(&mut Value)) {
    for (k, v) in v.as_object_mut().into_iter().flatten() {
        if k.ends_with("Texture") && v.get("index").is_some() {
            change(&mut v["index"]);
        } else if v.is_object() {
            pictures(v, change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat sheet of many squares becomes two faces, a bump that counts stays.
    #[test]
    fn flat_things_need_few_corners() {
        let sheet = |bump: f32| {
            let n = 12;
            let at: Vec<[f32; 3]> = (0..=n)
                .flat_map(|j| (0..=n).map(move |i| [i as f32, if (i, j) == (6, 6) { bump } else { 0.0 }, j as f32]))
                .collect();
            let i = |x: usize, y: usize| y * (n + 1) + x;
            let index = (0..n * n)
                .flat_map(|k| {
                    let (x, y) = (k % n, k / n);
                    [i(x, y), i(x, y + 1), i(x + 1, y), i(x + 1, y), i(x, y + 1), i(x + 1, y + 1)]
                })
                .collect();
            Piece { up: vec![[0.0, 1.0, 0.0]; at.len()], at, colour: vec![], index, painted: false }
        };
        assert_eq!(fewer(&sheet(0.0), 0.01).len(), 6);
        assert_eq!(fewer(&sheet(0.004), 0.01).len(), 6);
        assert!(fewer(&sheet(0.5), 0.01).len() > 6);
    }

    /// Two sheets close to each other are a sail, and stay one.
    #[test]
    fn a_thin_sail_keeps_its_edge() {
        let n = 8;
        let (mut at, mut up, mut index) = (vec![], vec![], vec![]);
        for (z, to) in [(0.0f32, 1.0f32), (-0.01, -1.0)] {
            let first = at.len();
            for j in 0..=n {
                for i in 0..=n {
                    at.push([i as f32, j as f32, z + 0.02 * (i * j % 3) as f32 * 0.1]);
                    up.push([0.0, 0.0, to]);
                }
            }
            for k in 0..n * n {
                let c = |x: usize, y: usize| first + (k / n + y) * (n + 1) + k % n + x;
                let mut f = [c(0, 0), c(1, 0), c(1, 1), c(0, 0), c(1, 1), c(0, 1)];
                if to < 0.0 {
                    f.reverse();
                }
                index.extend(f);
            }
        }
        let p = Piece { at, up, colour: vec![], index, painted: false };
        let few = fewer(&p, 0.08);
        assert!(few.len() < p.index.len() / 4, "{}", few.len());
        for corner in [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]] {
            for to in [1.0, -1.0] {
                let near = |i: &usize| (0..2).all(|k| (p.at[*i][k] - corner[k]).abs() < 0.09) && p.up[*i][2] == to;
                assert!(few.iter().any(near), "{corner:?} is gone");
            }
        }
    }

    /// Each side of a box keeps the corners that look its way.
    #[test]
    fn sides_keep_their_light() {
        let (mut at, mut up, mut index) = (vec![], vec![], vec![]);
        for (k, way) in [(1, 1.0f32), (0, 1.0)] {
            let first = at.len();
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                let mut p = [0.0; 3];
                (p[k], p[(k + 1) % 3], p[(k + 2) % 3]) = (1.0, a, b);
                let mut n = [0.0; 3];
                n[k] = way;
                at.push(p);
                up.push(n);
            }
            index.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
        let p = Piece { at, up, colour: vec![], index, painted: false };
        for t in fewer(&p, 0.001).chunks_exact(3) {
            assert!(t.iter().all(|i| p.up[*i] == p.up[t[0]]), "{t:?}");
        }
    }
}
