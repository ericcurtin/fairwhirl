// SPDX-License-Identifier: Apache-2.0
//! Fewer pieces for phones. A boat of twelve colours is drawn twelve times, and each time costs the
//! processor as much as a golfer's shirt. So the colours go into the corners, one small picture
//! keeps how much each of them shines, and what is far away becomes one piece altogether.

use crate::{Result, phone::Model};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A picture of a model, small enough to take colours from.
pub struct Paint {
    pub px: Vec<u8>,
    pub w: usize,
    pub h: usize,
}

impl Paint {
    /// The colour at a place, or the usual one of the whole picture, in light and not as it is stored.
    fn at(&self, uv: Option<[f32; 2]>) -> [f32; 3] {
        let light = |p: &[u8]| -> [f32; 3] { std::array::from_fn(|k| (p[k] as f32 / 255.0).powf(2.2)) };
        if let Some(uv) = uv {
            let place = |v: f32, n: usize| ((v.rem_euclid(1.0) * n as f32) as usize).min(n - 1);
            return light(&self.px[(place(uv[1], self.h) * self.w + place(uv[0], self.w)) * 4..]);
        }
        let mut all = [0.0; 3];
        // What is clear has no colour that counts.
        let seen = self.px.chunks_exact(4).filter(|p| p[3] > 127);
        let n = seen.clone().count().max(1) as f32;
        seen.for_each(|p| light(p).iter().zip(&mut all).for_each(|(c, a)| *a += c / n));
        all
    }
}

impl Paint {
    /// Whether it has parts of very different brightness, such as stripes.
    fn bold(&self) -> bool {
        let usual = self.at(None);
        let n = (self.px.len() / 4) as f32;
        let off = |p: &[u8]| (0..3).map(|k| ((p[k] as f32 / 255.0).powf(2.2) - usual[k]).powi(2)).sum::<f32>();
        (self.px.chunks_exact(4).map(off).sum::<f32>() / n).sqrt() > 0.25
    }
}

/// The picture of how things shine: steps of roughness to the right, of metal downwards, each four dots wide.
const DULL: usize = 16;
const METAL: usize = 4;

pub fn shine() -> (Vec<u8>, u32, u32) {
    let (w, h) = (DULL * 4, METAL * 4);
    let dot = |i: usize| {
        let step = |v: usize, n: usize| (v / 4 * 255 / (n - 1)) as u8;
        [255, step(i % w, DULL), step(i / w, METAL), 255]
    };
    ((0..w * h).flat_map(dot).collect(), w as u32, h as u32)
}

fn shines(dull: f32, metal: f32) -> [f32; 2] {
    let place = |v: f32, n: usize| ((v.clamp(0.0, 1.0) * (n - 1) as f32).round() + 0.5) / n as f32;
    [place(dull, DULL), place(metal, METAL)]
}

#[derive(Default)]
struct Shape {
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    colour: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// The numbers of one list, `n` in an entry.
fn numbers(m: &Model, i: &Value) -> Option<(Vec<f32>, usize)> {
    let a = &m.json["accessors"][i.as_u64()? as usize];
    let v = &m.json["bufferViews"][a["bufferView"].as_u64()? as usize];
    let n = ["SCALAR", "VEC2", "VEC3", "VEC4"].iter().position(|t| a["type"] == *t)? + 1;
    let (size, most) = match a["componentType"].as_u64()? {
        5121 => (1, 255.0),
        5123 => (2, 65535.0),
        5125 => (4, 1.0),
        5126 => (4, 0.0),
        _ => return None,
    };
    if a.get("sparse").is_some() {
        return None;
    }
    let share = if a["normalized"].as_bool() == Some(true) { most } else { 1.0 };
    let from = (v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
    let step = v["byteStride"].as_u64().map_or(size * n, |s| s as usize);
    let mut out = vec![];
    for k in 0..a["count"].as_u64()? as usize {
        for b in m.bin.get(from + k * step..)?.get(..size * n)?.chunks_exact(size) {
            let whole = b.iter().rev().fold(0u32, |n, b| n << 8 | *b as u32);
            out.push(if most == 0.0 { f32::from_bits(whole) } else { whole as f32 / share });
        }
    }
    Some((out, n))
}

fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|x| x * 2.0);
    let c = cross(u, t);
    std::array::from_fn(|k| v[k] + q[3] * t[k] + c[k])
}

impl Shape {
    /// Adds a piece. Its colour is `flat` for one without a picture.
    fn add(
        &mut self,
        m: &Model,
        p: &Value,
        paints: &BTreeMap<u64, Paint>,
        place: impl Fn([f32; 3], bool) -> [f32; 3],
    ) -> Option<()> {
        let list = |name: &str| numbers(m, &p["attributes"][name]);
        let three = |v: Vec<f32>| v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
        let (at, up) = (three(list("POSITION")?.0), three(list("NORMAL")?.0));
        let colour = list("COLOR_0");
        let uv = list("TEXCOORD_0").map(|(v, _)| v.chunks_exact(2).map(|c| [c[0], c[1]]).collect::<Vec<_>>());
        let mat = &m.json["materials"][p["material"].as_u64()? as usize];
        let how = &mat["pbrMetallicRoughness"];
        let one = |v: &Value, usual: f32| v.as_f64().map_or(usual, |v| v as f32);
        let base: [f32; 4] = std::array::from_fn(|k| one(&how["baseColorFactor"][k], 1.0));
        let glow: [f32; 3] = std::array::from_fn(|k| one(&mat["emissiveFactor"][k], 0.0));
        let picture = |t: &Value| paints.get(&m.json["textures"][t["index"].as_u64()? as usize]["source"].as_u64()?);
        let paint = picture(&how["baseColorTexture"]);
        // A picture that lies on the piece once has its colours where they belong. One that repeats has only its usual colour.
        let once = uv.as_ref().is_some_and(|uv| uv.iter().flatten().all(|v| (-0.01..=1.01).contains(v)));
        let usual = paint.map(|p| p.at(None));
        let (mut dull, mut metal) = (one(&how["roughnessFactor"], 1.0), one(&how["metallicFactor"], 1.0));
        if let Some(p) = picture(&how["metallicRoughnessTexture"]) {
            let [_, g, b] = p.at(None).map(|v| v.powf(1.0 / 2.2));
            (dull, metal) = (dull * g, metal * b);
        }
        let (faces, _) = numbers(m, &p["indices"])?;
        let mut faces: Vec<u32> = faces.iter().map(|i| *i as u32).collect();
        // Stripes between two corners would be lost, so there more corners are needed.
        let (mut at, mut up, mut uv) = (at, up, uv);
        let mut from: Vec<usize> = (0..at.len()).collect();
        if let (Some(uv), true) = (&mut uv, once && faces.len() < 600 && paint.is_some_and(Paint::bold)) {
            for _ in 0..4 {
                let wide = |a: u32, b: u32| {
                    let (a, b) = (uv[a as usize], uv[b as usize]);
                    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) > 0.09
                };
                if !faces.chunks_exact(3).any(|t| wide(t[0], t[1]) || wide(t[1], t[2]) || wide(t[2], t[0])) {
                    break;
                }
                let mut middle = BTreeMap::new();
                let mut more = vec![];
                for t in faces.chunks_exact(3) {
                    let [d, e, f] = [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| {
                        *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                            let (a, b) = (a as usize, b as usize);
                            at.push(std::array::from_fn(|k| (at[a][k] + at[b][k]) * 0.5));
                            up.push(std::array::from_fn(|k| (up[a][k] + up[b][k]) * 0.5));
                            uv.push(std::array::from_fn(|k| (uv[a][k] + uv[b][k]) * 0.5));
                            from.push(from[a]);
                            at.len() as u32 - 1
                        })
                    });
                    more.extend([t[0], d, f, d, t[1], e, f, e, t[2], d, e, f]);
                }
                faces = more;
            }
        }
        let first = self.at.len() as u32;
        for i in 0..at.len() {
            let own = match (paint, &uv) {
                (Some(p), Some(uv)) if once => p.at(Some(uv[i])),
                _ => usual.unwrap_or([1.0; 3]),
            };
            let c: [f32; 3] = std::array::from_fn(|k| colour.as_ref().map_or(1.0, |(v, n)| v[from[i] * n + k]));
            self.at.push(place(at[i], true));
            self.up.push(place(up[i], false));
            self.uv.push(shines(dull, metal));
            self.colour.push(
                [0, 1, 2]
                    .map(|k| (own[k] * c[k] * base[k] + glow[k]).min(1.0))
                    .into_iter()
                    .chain([1.0])
                    .collect::<Vec<_>>()
                    .try_into()
                    .ok()?,
            );
        }
        self.faces.extend(faces.iter().map(|i| first + i));
        // A sail is seen from behind too, and the joined piece has only one side.
        if mat["doubleSided"].as_bool() == Some(true) {
            let n = at.len() as u32;
            for i in first as usize..(first + n) as usize {
                self.at.push(self.at[i]);
                self.up.push(self.up[i].map(|v| -v));
                self.uv.push(self.uv[i]);
                self.colour.push(self.colour[i]);
            }
            self.faces.extend(faces.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).map(|i| first + n + i));
        }
        Some(())
    }

    /// Writes itself behind what a model has, and gives the piece.
    fn write(&self, m: &mut Model, material: usize) -> Value {
        let mut list = |bytes: Vec<u8>, count: usize, about: Value| {
            m.bin.resize(m.bin.len().next_multiple_of(4), 0);
            let (from, len) = (m.bin.len(), bytes.len());
            m.bin.extend(bytes);
            let views = m.json["bufferViews"].as_array_mut().map_or(0, |v| {
                v.push(json!({ "buffer": 0, "byteOffset": from, "byteLength": len }));
                v.len() - 1
            });
            let mut a = about;
            (a["bufferView"], a["count"]) = (json!(views), json!(count));
            m.json["accessors"].as_array_mut().map_or(0, |v| {
                v.push(a);
                v.len() - 1
            })
        };
        let bytes = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<_>>();
        let edge = |f: fn(f32, f32) -> f32, from: f32| -> Vec<f32> {
            (0..3).map(|k| self.at.iter().fold(from, |a, p| f(a, p[k]))).collect()
        };
        let n = self.at.len();
        let float = |t: &str| json!({ "componentType": 5126, "type": t });
        let mut at = float("VEC3");
        (at["min"], at["max"]) = (json!(edge(f32::min, f32::MAX)), json!(edge(f32::max, f32::MIN)));
        let at = list(bytes(self.at.as_flattened()), n, at);
        let up = list(bytes(self.up.as_flattened()), n, float("VEC3"));
        let uv = list(bytes(self.uv.as_flattened()), n, float("VEC2"));
        let colour = self.colour.as_flattened().iter().flat_map(|c| ((c * 65535.0 + 0.5) as u16).to_le_bytes()).collect();
        let colour = list(colour, n, json!({ "componentType": 5123, "type": "VEC4", "normalized": true }));
        let faces = self.faces.iter().flat_map(|i| i.to_le_bytes()).collect();
        let faces = list(faces, self.faces.len(), json!({ "componentType": 5125, "type": "SCALAR" }));
        json!({ "attributes": { "POSITION": at, "NORMAL": up, "TEXCOORD_0": uv, "COLOR_0": colour }, "indices": faces, "material": material })
    }
}

/// Room for the picture of `shine` and a material that uses it.
fn plain(m: &mut Model, file: &str) -> usize {
    let mut push = |list: &str, v: Value| {
        if !m.json[list].is_array() {
            m.json[list] = json!([]);
        }
        m.json[list].as_array_mut().map_or(0, |a| {
            a.push(v);
            a.len() - 1
        })
    };
    let image = push("images", json!({ "uri": file }));
    let texture = push("textures", json!({ "source": image }));
    push("materials", json!({ "name": "joined", "pbrMetallicRoughness": { "metallicRoughnessTexture": { "index": texture } } }))
}

fn solid(mat: &Value) -> bool {
    mat["alphaMode"].as_str().is_none_or(|a| a == "OPAQUE")
}

/// Joins the pieces of each part that have no picture. Close up it looks as before.
pub fn colours(m: &mut Model, file: &str) -> Result<bool> {
    let alone = |m: &Model, p: &Value| {
        let mat = &m.json["materials"][p["material"].as_u64().unwrap_or(0) as usize];
        let how = &mat["pbrMetallicRoughness"];
        let glows = (0..3).any(|k| mat["emissiveFactor"][k].as_f64().unwrap_or(0.0) > 0.0);
        solid(mat)
            && !glows
            && mat["doubleSided"].as_bool() != Some(true)
            && mat.get("extensions").is_none()
            && how.get("baseColorTexture").is_none()
            && how.get("metallicRoughnessTexture").is_none()
            && p.get("targets").is_none()
            && p["attributes"].get("JOINTS_0").is_none()
    };
    let (mut material, none) = (None, BTreeMap::new());
    for i in 0..m.json["meshes"].as_array().map_or(0, Vec::len) {
        let all = m.json["meshes"][i]["primitives"].as_array().cloned().unwrap_or_default();
        let (join, mut keep): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| alone(m, p));
        if join.len() < 2 {
            continue;
        }
        let mut s = Shape::default();
        for p in &join {
            s.add(m, p, &none, |v, _| v).ok_or("this model cannot be joined")?;
        }
        let mat = *material.get_or_insert_with(|| plain(m, file));
        keep.push(s.write(m, mat));
        m.json["meshes"][i]["primitives"] = json!(keep);
    }
    Ok(material.is_some())
}

/// The whole model as one piece for far away, with the colours of its pictures. Glass is solid there,
/// and leaves on a wall are left out.
pub fn whole(m: &Model, paints: &BTreeMap<u64, Paint>, file: &str) -> Result<Model> {
    let mut s = Shape::default();
    let nodes = m.json["nodes"].as_array().cloned().unwrap_or_default();
    let mut above = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        n["children"].as_array().into_iter().flatten().filter_map(Value::as_u64).for_each(|c| above[c as usize] = Some(i));
    }
    for (i, n) in nodes.iter().enumerate() {
        let Some(mesh) = n["mesh"].as_u64() else { continue };
        let place = |mut v: [f32; 3], point: bool| {
            let mut at = Some(i);
            while let Some(k) = at {
                let list = |name: &str, usual: f32| -> [f32; 4] {
                    std::array::from_fn(|j| nodes[k][name][j].as_f64().map_or(usual, |v| v as f32))
                };
                let (turn, size, way) = (list("rotation", 0.0), list("scale", 1.0), list("translation", 0.0));
                let turn = if nodes[k].get("rotation").is_some() { turn } else { [0.0, 0.0, 0.0, 1.0] };
                if point {
                    v = turned(turn, std::array::from_fn(|j| v[j] * size[j]));
                    v = std::array::from_fn(|j| v[j] + way[j]);
                } else {
                    v = turned(turn, v);
                }
                at = above[k];
            }
            v
        };
        for p in m.json["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
            if m.json["materials"][p["material"].as_u64().unwrap_or(0) as usize]["alphaMode"] != "MASK" {
                s.add(m, p, paints, place).ok_or("this model has no far copy")?;
            }
        }
    }
    let mut out = Model {
        json: json!({
            "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": [0] }], "nodes": [{ "name": "far", "mesh": 0 }],
            "buffers": [], "bufferViews": [], "accessors": [],
        }),
        bin: vec![],
    };
    let material = plain(&mut out, file);
    let piece = s.write(&mut out, material);
    out.json["meshes"] = json!([{ "primitives": [piece] }]);
    out.json["buffers"] = json!([{ "byteLength": out.bin.len() }]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_shining_has_its_place() {
        let (px, w, h) = shine();
        for (dull, metal) in [(0.0, 0.0), (0.4, 1.0), (0.8, 0.0), (1.0, 1.0)] {
            let uv = shines(dull, metal);
            let at = ((uv[1] * h as f32) as usize * w as usize + (uv[0] * w as f32) as usize) * 4;
            let near = |v: u8, want: f32, step: f32| (v as f32 / 255.0 - want).abs() <= step;
            assert!(near(px[at + 1], dull, 0.04) && near(px[at + 2], metal, 0.17), "{dull} {metal}");
        }
    }

    #[test]
    fn a_picture_that_repeats_gives_its_usual_colour() {
        let px = [[255u8, 0, 0, 255], [0, 0, 255, 255]].concat();
        let p = Paint { px, w: 2, h: 1 };
        assert_eq!(p.at(Some([0.1, 0.5])), [1.0, 0.0, 0.0]);
        assert_eq!(p.at(Some([1.9, 0.5])), [0.0, 0.0, 1.0]);
        assert_eq!(p.at(None), [0.5, 0.0, 0.5]);
        assert!(p.bold());
    }
}
