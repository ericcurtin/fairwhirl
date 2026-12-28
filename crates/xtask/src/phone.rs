// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask phone FROM TO`: the asset bundle for phones. The names stay, the pictures become
//! smaller and are packed in the way phone graphics chips read them, so that a hole fits in memory.

use crate::{
    Result, drawn, far, join, shaders,
    util::{self, read, sha256, write},
};
use fairwhirl_content::course::file_name;
use fairwhirl_texels::{Packed, halve, most};
use meshopt::{SimplifyOptions, VertexDataAdapter, simplify};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Tells the game that this is the bundle for phones.
pub const MARK: &str = "phone.txt";
/// Raise this when pictures of the same settings come out differently.
const VERSION: u8 = 1;
/// Side of the pictures that the ground is made of.
const GROUND: u32 = 512;

/// Buildings that are only seen from far away, and how close their corners may lie in metres.
const FAR: [&str; 5] = ["_lod1", "village_a", "village_b", "village_white", "town_"];
const CELL: f32 = 0.25;
/// The same for copies of buildings and boats that are shown from 40 m on, where a dot of the picture is 7 cm wide.
const AWAY: f32 = 0.12;

/// The share of triangles that a part of a model keeps, and how far its surface may move, as a share
/// of its size. A golfer is no more than 250 pixels tall on a phone. Loose leaves cannot be made fewer.
fn share(name: &str, part: &str) -> (f32, f32) {
    match name.split_once('/').map_or("", |n| n.0) {
        "people" if name.contains("crowd") => (0.5, 0.01),
        "people" if ["brows", "lashes", "eyes", "mouth", "moustache"].contains(&part) => (0.5, 0.02),
        "people" if part == "skin" => (0.35, 0.004),
        "people" => (0.25, 0.01),
        "village" if FAR.iter().any(|f| name.contains(f)) => (0.3, 0.02),
        "village" => (0.45, 0.006),
        "props" if name.contains("_lod1") => (0.4, 0.02),
        "props" => (0.5, 0.01),
        _ => (1.0, 0.0),
    }
}

fn plain(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes)?.into_rgba8();
    let (w, h) = img.dimensions();
    Ok((img.into_raw(), w, h))
}

fn shrink((mut px, mut w, mut h): (Vec<u8>, u32, u32), most: u32) -> (Vec<u8>, u32, u32) {
    let cutout = px.chunks_exact(4).any(|p| p[3] < 250);
    while w.max(h) > most {
        px = halve(&px, w as usize, h as usize, cutout);
        (w, h) = (w / 2, h / 2);
    }
    (px, w, h)
}

/// Keeps what was made before, because packing takes a while.
fn kept(keep: &Path, parts: &[&[u8]], size: u32, make: impl FnOnce() -> Result<Option<Packed>>) -> Result<Option<Vec<u8>>> {
    let mut sum = Sha256::new();
    parts.iter().for_each(|p| sum.update(p));
    sum.update([VERSION]);
    sum.update(size.to_le_bytes());
    let file = keep.join(format!("{:x}", sum.finalize()));
    if let Ok(b) = fs::read(&file) {
        return Ok(Some(b));
    }
    let Some(b) = make()?.map(|p| p.write()) else { return Ok(None) };
    // Another program or thread may write the same file at this moment.
    let part = file.with_extension(format!("{}-{:?}", std::process::id(), std::thread::current().id()));
    fs::write(&part, &b)?;
    fs::rename(&part, &file)?;
    Ok(Some(b))
}

fn pack(keep: &Path, bytes: &[u8], most: u32) -> Result<Vec<u8>> {
    let made = kept(keep, &[bytes], most, || {
        let (px, w, h) = shrink(plain(bytes)?, most);
        Ok(Packed::new(&px, w, h, true))
    })?;
    Ok(made.unwrap_or_else(|| bytes.to_vec()))
}

/// Slope, roughness and hollows of a kind of ground in one picture, as `land.rs` would pack them.
fn relief(keep: &Path, n: &[u8], r: &[u8]) -> Result<Vec<u8>> {
    let made = kept(keep, &[n, r], GROUND, || {
        let ((n, w, h), (r, rw, rh)) = (shrink(plain(n)?, GROUND), shrink(plain(r)?, GROUND));
        if (w, h) != (rw, rh) {
            return Err("relief and roughness differ in size".into());
        }
        let px: Vec<u8> = n.chunks_exact(4).zip(r.chunks_exact(4)).flat_map(|(n, r)| [n[0], n[1], r[1], r[0]]).collect();
        Ok(Packed::new(&px, w, h, true))
    })?;
    made.ok_or_else(|| "this ground picture has an odd size".into())
}

/// The corners and faces of a part of a model.
pub struct Piece {
    pub at: Vec<[f32; 3]>,
    pub up: Vec<[f32; 3]>,
    /// The upper bytes of the colours, when it has some.
    pub colour: Vec<Vec<u8>>,
    pub index: Vec<usize>,
    /// Whether a picture lies on it.
    pub painted: bool,
}

pub struct Model {
    pub json: Value,
    pub bin: Vec<u8>,
}

impl Model {
    pub fn read(b: &[u8]) -> Result<Self> {
        let word = |at: usize| b.get(at..at + 4).and_then(|w| w.try_into().ok()).map(|w| u32::from_le_bytes(w) as usize);
        let bad = "not a GLB file";
        let len = word(12).ok_or(bad)?;
        let json = serde_json::from_slice(b.get(20..20 + len).ok_or(bad)?)?;
        let size = word(20 + len).unwrap_or(0);
        let bin = b.get(28 + len..28 + len + size).unwrap_or_default().to_vec();
        Ok(Self { json, bin })
    }

    fn write(&self) -> Result<Vec<u8>> {
        let mut text = serde_json::to_vec(&self.json)?;
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut bin = self.bin.clone();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let mut out = b"glTF".to_vec();
        for n in [2, 28 + text.len() + bin.len(), text.len()] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(b"JSON");
        out.extend(text);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        Ok(out)
    }

    /// Pictures of skin, which is seen from close by.
    fn skin(&self) -> BTreeSet<u64> {
        let j = &self.json;
        let mats = j["materials"].as_array().into_iter().flatten();
        mats.filter(|m| m["name"] == "skin")
            .filter_map(|m| m["pbrMetallicRoughness"]["baseColorTexture"]["index"].as_u64())
            .filter_map(|t| j["textures"][t as usize]["source"].as_u64())
            .collect()
    }

    /// Leaves out triangles that hardly change the shape, and puts the others in a good order.
    fn sort(&mut self, share: impl Fn(&str) -> (f32, f32)) {
        let place = |j: &Value, i: u64| -> Option<(usize, usize, u64)> {
            let a = &j["accessors"][i as usize];
            let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap_or(0) as usize];
            let from = v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
            a.get("sparse").is_none().then_some((from as usize, a["count"].as_u64()? as usize, a["componentType"].as_u64()?))
        };
        let j = &self.json;
        let parts = j["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array().into_iter().flatten());
        let lists: BTreeMap<u64, (Option<u64>, String)> = parts
            .filter(|p| p["mode"].as_u64().unwrap_or(4) == 4)
            .filter_map(|p| {
                let paint = &j["materials"][p["material"].as_u64().unwrap_or(0) as usize]["name"];
                Some((p["indices"].as_u64()?, (p["attributes"]["POSITION"].as_u64(), paint.as_str().unwrap_or("").to_string())))
            })
            .collect();
        for (i, (at, paint)) in lists {
            let Some((from, count, kind)) = place(&self.json, i) else { continue };
            let wide = match kind {
                5123 => 2,
                5125 => 4,
                _ => continue,
            };
            let Some(bytes) = self.bin.get(from..from + count / 3 * 3 * wide) else { continue };
            let mut index: Vec<u32> =
                bytes.chunks_exact(wide).map(|b| b.iter().rev().fold(0, |n, b| n << 8 | *b as u32)).collect();
            let (keep, off) = share(&paint);
            if keep < 1.0
                && let Some((from, n, 5126)) = at.and_then(|a| place(&self.json, a))
                && let Some(b) = self.bin.get(from..from + n * 12)
                && let Ok(corners) = VertexDataAdapter::new(b, 12, 0)
            {
                let few =
                    simplify(&index, &corners, (index.len() as f32 * keep) as usize / 3 * 3, off, SimplifyOptions::None, None);
                if !few.is_empty() {
                    index = few;
                }
            }
            let index = order(&index);
            for (b, n) in self.bin[from..].chunks_exact_mut(wide).zip(&index) {
                b.copy_from_slice(&n.to_le_bytes()[..wide]);
            }
            self.json["accessors"][i as usize]["count"] = json!(index.len());
        }
    }

    /// Puts the corners in the order in which the faces ask for them and drops those that no face
    /// needs any more, so that a graphics card reads as little memory as possible.
    pub fn gather(&mut self) {
        let mut parts = vec![];
        for p in self.json["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array()).flatten() {
            let more = p["targets"].as_array().into_iter().flatten();
            let lists = more.chain([&p["attributes"]]).filter_map(Value::as_object).flat_map(|o| o.values());
            parts.push((p["indices"].as_u64(), lists.filter_map(Value::as_u64).collect::<BTreeSet<_>>()));
        }
        let mut users = BTreeMap::<u64, usize>::new();
        parts.iter().flat_map(|(i, lists)| i.iter().chain(lists)).for_each(|a| *users.entry(*a).or_default() += 1);
        // Where a list begins, its length, the size of one entry and how far apart they are.
        let list = |i: u64| -> Option<[usize; 4]> {
            let a = &self.json["accessors"][i as usize];
            let v = &self.json["bufferViews"][a["bufferView"].as_u64()? as usize];
            let one = match a["componentType"].as_u64()? {
                5120 | 5121 => 1,
                5122 | 5123 => 2,
                5125 | 5126 => 4,
                _ => return None,
            };
            let many = ["SCALAR", "VEC2", "VEC3", "VEC4"].iter().position(|t| a["type"] == *t)? + 1;
            let from = v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
            let (from, count, size) = (from as usize, a["count"].as_u64()? as usize, one * many);
            let step = v["byteStride"].as_u64().map_or(size, |s| s as usize);
            let whole = count > 0 && from + (count - 1) * step + size <= self.bin.len();
            (whole && a.get("sparse").is_none()).then_some([from, count, size, step])
        };
        let mut jobs = vec![];
        for (index, lists) in &parts {
            let alone = index.iter().chain(lists).all(|a| users[a] == 1);
            let Some(index) = index.filter(|_| alone).and_then(list) else { continue };
            let Some(places) = lists.iter().map(|a| list(*a)).collect::<Option<Vec<_>>>() else { continue };
            jobs.push((index, lists.iter().copied().zip(places).collect::<Vec<_>>()));
        }
        for ([from, count, wide, step], lists) in jobs {
            if step != wide {
                continue;
            }
            let (mut place, mut kept) = (BTreeMap::new(), vec![]);
            for b in self.bin[from..from + count * wide].chunks_exact_mut(wide) {
                let old = b.iter().rev().fold(0, |n, b| n << 8 | *b as usize);
                let new = *place.entry(old).or_insert_with(|| {
                    kept.push(old);
                    kept.len() - 1
                });
                b.copy_from_slice(&(new as u32).to_le_bytes()[..wide]);
            }
            for (a, [from, count, size, step]) in lists {
                let old: Vec<u8> = (0..count).flat_map(|i| &self.bin[from + i * step..][..size]).copied().collect();
                for i in 0..count {
                    let to = &mut self.bin[from + i * step..][..size];
                    match kept.get(i) {
                        Some(k) => to.copy_from_slice(&old[k * size..(k + 1) * size]),
                        None => to.fill(0),
                    }
                }
                self.json["accessors"][a as usize]["count"] = json!(kept.len());
            }
        }
    }

    /// Joins corners that lie in the same cell and face the same way, and drops what that flattens.
    /// Only for models without bones, once their pictures are out. With `colours` only those of one colour.
    fn thin(&mut self, cell: f32, colours: bool) -> Result<()> {
        self.rebuild(|p| {
            let mut cells = BTreeMap::new();
            let one: Vec<usize> = (p.at.iter().zip(&p.up).enumerate())
                .map(|(i, (at, n))| {
                    let (at, n) = (at.map(|x| (x / cell).round() as i32), n.map(|x| (x * 1.4).round() as i32));
                    let c = p.colour.get(i).filter(|_| colours).map(|c| c.iter().map(|c| c >> 5).collect::<Vec<_>>());
                    *cells.entry((at, n, c)).or_insert(i)
                })
                .collect();
            p.index.iter().map(|i| one[*i]).collect()
        })
    }

    /// Makes every piece anew from the corners that `pick` wants for its faces, and drops the others.
    pub fn rebuild(&mut self, pick: impl Fn(&Piece) -> Vec<usize>) -> Result<()> {
        let old = self.json["accessors"].as_array().cloned().unwrap_or_default();
        let views = self.json["bufferViews"].as_array().cloned().unwrap_or_default();
        // The bytes of a list and the size of one entry.
        let list = |i: &Value| -> Option<(&[u8], usize)> {
            let a = old.get(i.as_u64()? as usize)?;
            let v = views.get(a["bufferView"].as_u64()? as usize)?;
            let one = match a["componentType"].as_u64()? {
                5121 => 1,
                5123 => 2,
                5125 | 5126 => 4,
                _ => return None,
            };
            let size = one
                * match a["type"].as_str()? {
                    "SCALAR" => 1,
                    "VEC2" => 2,
                    "VEC3" => 3,
                    "VEC4" => 4,
                    _ => return None,
                };
            let from = (v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
            let tight = v["byteStride"].as_u64().is_none_or(|s| s as usize == size) && a.get("sparse").is_none();
            let bytes = self.bin.get(from..from + a["count"].as_u64()? as usize * size)?;
            tight.then_some((bytes, size))
        };
        let floats = |b: &[u8]| -> [f32; 3] {
            std::array::from_fn(|k| f32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]]))
        };
        let (mut bin, mut new, mut left) = (vec![], vec![], vec![]);
        let mut add = |a: &Value, bytes: Vec<u8>, count: usize| {
            bin.resize(usize::next_multiple_of(bin.len(), 4), 0);
            left.push(json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len() }));
            bin.extend(bytes);
            let mut a = a.clone();
            (a["bufferView"], a["count"]) = (json!(left.len() - 1), json!(count));
            a.as_object_mut().map(|a| a.remove("byteOffset"));
            new.push(a);
            json!(new.len() - 1)
        };
        let mut meshes = self.json["meshes"].clone();
        for m in meshes.as_array_mut().into_iter().flatten() {
            for p in m["primitives"].as_array_mut().into_iter().flatten() {
                let odd = "this model cannot be made thinner";
                let (at, _) = list(&p["attributes"]["POSITION"]).ok_or(odd)?;
                let (up, _) = list(&p["attributes"]["NORMAL"]).ok_or(odd)?;
                let (index, wide) = list(&p["indices"]).ok_or(odd)?;
                let colour = list(&p["attributes"]["COLOR_0"]);
                let index = index.chunks_exact(wide).map(|b| b.iter().rev().fold(0, |n, b| n << 8 | *b as usize)).collect();
                let piece = Piece {
                    at: at.chunks_exact(12).map(floats).collect(),
                    up: up.chunks_exact(12).map(floats).collect(),
                    // The upper half of each number is enough.
                    colour: colour.map_or(vec![], |(c, size)| {
                        c.chunks_exact(size).map(|c| c.iter().skip(1).step_by(2).copied().collect()).collect()
                    }),
                    index,
                    painted: self.json["materials"][p["material"].as_u64().unwrap_or(0) as usize]["pbrMetallicRoughness"]
                        .get("baseColorTexture")
                        .is_some()
                        && colour.is_none(),
                };
                let (mut place, mut kept, mut faces, mut seen) = (BTreeMap::new(), vec![], vec![], BTreeSet::new());
                for t in pick(&piece).chunks_exact(3) {
                    let [a, b, c] = [t[0], t[1], t[2]];
                    if a == b || b == c || c == a || !seen.insert([a, b, c]) {
                        continue;
                    }
                    for i in [a, b, c] {
                        let n = *place.entry(i).or_insert_with(|| {
                            kept.push(i);
                            kept.len() - 1
                        });
                        faces.push(n as u32);
                    }
                }
                if faces.is_empty() {
                    // A model without any faces is not allowed.
                    (kept, faces) = (vec![piece.index[0]], vec![0; 3]);
                }
                for (_, a) in p["attributes"].as_object_mut().into_iter().flatten() {
                    let (bytes, size) = list(a).ok_or(odd)?;
                    let own = kept.iter().flat_map(|i| &bytes[i * size..(i + 1) * size]).copied().collect();
                    *a = add(&old[a.as_u64().unwrap_or(0) as usize], own, kept.len());
                }
                let short = kept.len() < 65536;
                let bytes = faces.iter().flat_map(|n| n.to_le_bytes().into_iter().take(if short { 2 } else { 4 })).collect();
                let kind = json!({ "componentType": if short { 5123 } else { 5125 }, "type": "SCALAR" });
                p["indices"] = add(&kind, bytes, faces.len());
            }
        }
        self.json["buffers"] = json!([{ "byteLength": bin.len() }]);
        (self.json["meshes"], self.json["accessors"], self.json["bufferViews"]) = (meshes, json!(new), json!(left));
        self.bin = bin;
        Ok(())
    }

    /// Drops the numbers that nothing uses any more.
    fn tidy(&mut self) {
        let old = self.json["accessors"].as_array().cloned().unwrap_or_default();
        let views = self.json["bufferViews"].as_array().cloned().unwrap_or_default();
        let (mut place, mut lists) = (BTreeMap::<u64, usize>::new(), vec![]);
        let mut moved = |a: &mut Value| {
            if let Some(i) = a.as_u64() {
                let n = *place.entry(i).or_insert_with(|| {
                    lists.push(old[i as usize].clone());
                    lists.len() - 1
                });
                *a = json!(n);
            }
        };
        for p in self.json["meshes"].as_array_mut().into_iter().flatten().flat_map(|m| m["primitives"].as_array_mut()).flatten() {
            moved(&mut p["indices"]);
            p["attributes"].as_object_mut().into_iter().flatten().for_each(|(_, a)| moved(a));
        }
        let (mut bin, mut left, mut seen) = (vec![], vec![], BTreeMap::<u64, usize>::new());
        for a in &mut lists {
            let Some(v) = a["bufferView"].as_u64() else { continue };
            let n = *seen.entry(v).or_insert_with(|| {
                let mut v = views[v as usize].clone();
                let from = v["byteOffset"].as_u64().unwrap_or(0) as usize;
                bin.resize(usize::next_multiple_of(bin.len(), 4), 0);
                let to = bin.len();
                bin.extend_from_slice(&self.bin[from..from + v["byteLength"].as_u64().unwrap_or(0) as usize]);
                v["byteOffset"] = json!(to);
                left.push(v);
                left.len() - 1
            });
            a["bufferView"] = json!(n);
        }
        self.json["buffers"] = json!([{ "byteLength": bin.len() }]);
        (self.json["accessors"], self.json["bufferViews"], self.bin) = (json!(lists), json!(left), bin);
    }

    /// Takes out the pictures inside, and closes the gaps they leave.
    fn pictures(&mut self) -> Vec<(usize, Vec<u8>)> {
        let views: Vec<Value> = self.json["bufferViews"].as_array().cloned().unwrap_or_default();
        let part = |v: &Value| {
            let from = v["byteOffset"].as_u64().unwrap_or(0) as usize;
            from..from + v["byteLength"].as_u64().unwrap_or(0) as usize
        };
        let mut taken = BTreeMap::new();
        for (i, img) in self.json["images"].as_array().into_iter().flatten().enumerate() {
            if let Some(v) = img["bufferView"].as_u64() {
                taken.insert(v as usize, i);
            }
        }
        let out = taken.iter().map(|(v, i)| (*i, self.bin[part(&views[*v])].to_vec())).collect();
        let (mut bin, mut left, mut place) = (vec![], vec![], BTreeMap::new());
        for (i, v) in views.iter().enumerate().filter(|(i, _)| !taken.contains_key(i)) {
            let bytes = &self.bin[part(v)];
            bin.resize(bin.len().next_multiple_of(4), 0);
            let mut v = v.clone();
            v["byteOffset"] = json!(bin.len());
            bin.extend_from_slice(bytes);
            place.insert(i as u64, left.len());
            left.push(v);
        }
        let moved = |v: &mut Value| {
            if let Some(n) = v.get("bufferView").and_then(Value::as_u64).and_then(|n| place.get(&n)) {
                v["bufferView"] = json!(n);
            }
        };
        for a in self.json["accessors"].as_array_mut().into_iter().flatten() {
            moved(a);
            if let Some(s) = a.get_mut("sparse") {
                moved(&mut s["indices"]);
                moved(&mut s["values"]);
            }
        }
        self.json["buffers"] = json!([{ "byteLength": bin.len() }]);
        (self.json["bufferViews"], self.bin) = (Value::Array(left), bin);
        out
    }
}

/// Puts faces that share corners next to each other, because a graphics chip remembers only the
/// last few corners. After Sander, Nehab and Barczak, "Fast triangle reordering", 2007.
fn order(index: &[u32]) -> Vec<u32> {
    const KEPT: usize = 16;
    let count = index.iter().max().map_or(0, |m| *m as usize + 1);
    let mut faces = vec![vec![]; count];
    index.iter().enumerate().for_each(|(i, v)| faces[*v as usize].push(i / 3));
    let mut left: Vec<usize> = faces.iter().map(Vec::len).collect();
    let (mut used, mut time, mut now) = (vec![false; index.len() / 3], vec![0; count], KEPT + 1);
    let (mut out, mut trail, mut next) = (Vec::with_capacity(index.len()), vec![], 0);
    let mut at = index.first().map(|v| *v as usize);
    while let Some(v) = at {
        let mut near = vec![];
        for &f in &faces[v] {
            if std::mem::replace(&mut used[f], true) {
                continue;
            }
            for &c in &index[f * 3..f * 3 + 3] {
                out.push(c);
                let c = c as usize;
                near.push(c);
                left[c] -= 1;
                if now - time[c] > KEPT {
                    time[c] = now;
                    now += 1;
                }
            }
        }
        // The oldest corner that is still remembered when its faces are done.
        let age = |c: usize| if now - time[c] + 2 * left[c] <= KEPT { now - time[c] } else { 0 };
        at = near.iter().copied().filter(|c| left[*c] > 0).max_by_key(|c| age(*c));
        trail.extend(near);
        while at.is_none()
            && let Some(c) = trail.pop()
        {
            at = (left[c] > 0).then_some(c);
        }
        while at.is_none() && next < count {
            at = (left[next] > 0).then_some(next);
            next += 1;
        }
    }
    out
}

/// Set pieces of the courses get a copy for far away, unless they have one or move.
fn far_copy(from: &Path, name: &str, m: &Model) -> bool {
    let own = name.trim_end_matches(".glb");
    let site = own.rsplit('/').next().unwrap_or(own);
    let pieces =
        m.json["meshes"].as_array().into_iter().flatten().filter_map(|m| m["primitives"].as_array()).map(Vec::len).sum::<usize>();
    let used = fairwhirl_content::courses().iter().flat_map(|c| &c.holes).flat_map(|h| &h.sites).any(|s| file_name(&s.0) == site);
    (name.starts_with("village/") || name.starts_with("props/"))
        && used
        && pieces > 1
        && !FAR.iter().any(|f| name.contains(f))
        && !from.join(format!("{own}_lod1.glb")).exists()
        && !moving(m)
}

/// Whether parts of it move by themselves.
fn moving(m: &Model) -> bool {
    let moves =
        |n: &Value| ["spin_", "ride", "fall", "steam"].iter().any(|w| n["name"].as_str().is_some_and(|n| n.starts_with(w)));
    m.json["nodes"].as_array().into_iter().flatten().any(moves)
}

/// A model without its pictures, and the pictures.
fn model(from: &Path, keep: &Path, name: &str, bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut m = Model::read(bytes)?;
    let skin = m.skin();
    let folder = name.rsplit_once('/').map_or("", |n| n.0);
    let (mut out, mut paints) = (vec![], BTreeMap::new());
    let far = far_copy(from, name, &m);
    let own = name.rsplit('/').next().unwrap_or(name);
    // What is in somebody's hand is never far away, and the wind moves the flag.
    let piece = (name.starts_with("village/") || name.starts_with("props/"))
        && !["club_", "putter_", "ball.", "tee.", "flagstick"].iter().any(|n| own.starts_with(n))
        && !moving(&m);
    // Its parts are moved by the game, so they stay apart.
    let winged = own == "seagull.glb";
    for (i, b) in m.pictures() {
        if far || piece {
            let (px, w, h) = shrink(plain(&b)?, 64);
            paints.insert(i as u64, join::Paint { px, w: w as usize, h: h as usize });
        }
        let most = most(name, if skin.contains(&(i as u64)) { "skin" } else { "" });
        // Some people share a picture.
        let file = format!("tex/{}_{most}.jpg", &sha256(&b)[..12]);
        out.push((format!("{folder}/{file}"), pack(keep, &b, most)?));
        m.json["images"][i] = json!({ "uri": file });
    }
    if far || piece {
        // Many share a picture beside them.
        for (i, img) in m.json["images"].as_array().into_iter().flatten().enumerate() {
            if let Some(file) = img["uri"].as_str().filter(|_| !paints.contains_key(&(i as u64))) {
                let (px, w, h) = shrink(plain(&read(&from.join(folder).join(file))?)?, 64);
                paints.insert(i as u64, join::Paint { px, w: w as usize, h: h as usize });
            }
        }
    }
    if name.starts_with("village/") && FAR.iter().any(|f| name.contains(f)) {
        m.thin(CELL, false)?;
    }
    const SHINE: &str = "tex/shine.jpg";
    let mut all = vec![];
    let mut further = vec![];
    if far {
        let mut copy = join::whole(&m, &paints, SHINE)?;
        copy.thin(AWAY, true)?;
        all.push((name.replace(".glb", "_lod1.glb"), copy));
    }
    let mut plainer = vec![];
    if piece {
        // Another file takes over from some metres on.
        let next = far || from.join(name.replace(".glb", "_lod1.glb")).exists();
        if !next && !winged {
            plainer = far::copies(&m, &paints, SHINE, far::FAR, true)?;
        }
        if let Some((_, copy)) = all.first() {
            further = far::copies(copy, &paints, SHINE, far::FAR, false)?;
        }
    }
    if (name.starts_with("village/") || name.starts_with("props/")) && join::colours(&mut m, SHINE)? {
        m.tidy();
    }
    if piece && !name.contains("_lod1") {
        plainer.splice(0..0, far::copies(&m, &paints, SHINE, far::NEAR, false)?);
        if winged {
            plainer.extend(far::copies(&m, &paints, SHINE, far::FAR, false)?);
        }
    }
    if !all.is_empty() || !plainer.is_empty() || m.json["images"].as_array().into_iter().flatten().any(|i| i["uri"] == SHINE) {
        let (px, w, h) = join::shine();
        out.push((format!("{folder}/{SHINE}"), Packed::new(&px, w, h, true).ok_or("an odd size")?.write()));
    }
    all.push((name.to_string(), m));
    for (name, mut m) in all {
        m.sort(|part| share(&name, part));
        m.gather();
        far::put_all(&mut m, std::mem::take(if name.ends_with("_lod1.glb") && far { &mut further } else { &mut plainer }));
        out.push((name, m.write()?));
    }
    Ok(out)
}

/// What becomes of one file.
fn convert(from: &Path, keep: &Path, name: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let bytes = read(&from.join(name))?;
    let one = |b: Vec<u8>| Ok(vec![(name.to_string(), b)]);
    let picture = name.ends_with(".jpg") || name.ends_with(".png");
    let sky = name.strip_prefix("sky/");
    let ground = name.strip_prefix("ground/").and_then(|n| n.strip_suffix(".jpg"));
    match () {
        _ if name.ends_with(".glb") => model(from, keep, name, &bytes),
        // Pictures of the interface stay sharp, and these are read as numbers.
        _ if !picture || name.starts_with("cover/") || name.ends_with(".rgbe.png") => one(bytes),
        _ if name == "ground/noise.png" || name == "ground/waves_n.png" => one(bytes),
        _ if sky.is_some_and(|s| !s.ends_with("_low.jpg")) => Ok(vec![]),
        _ if let Some(g) = ground => match g.rsplit_once('_') {
            Some((_, "c")) => one(pack(keep, &bytes, GROUND)?),
            Some((kind, "n")) => one(relief(keep, &bytes, &read(&from.join(format!("ground/{kind}_r.jpg")))?)?),
            Some((_, "r")) => Ok(vec![]),
            _ => one(bytes),
        },
        _ => {
            let loose = !name.contains("/tex/");
            one(pack(keep, &bytes, most(name, if loose { "loose" } else { "" }))?)
        }
    }
}

/// Writes the bundle for phones and returns its files.
pub fn make(from: &Path, to: &Path, names: &[String]) -> Result<Vec<String>> {
    let keep = to.with_extension("kept");
    fs::create_dir_all(&keep)?;
    if to.exists() {
        fs::remove_dir_all(to)?;
    }
    let (next, done) = (AtomicUsize::new(0), Mutex::new(BTreeSet::new()));
    let work = || -> std::result::Result<(), String> {
        while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
            for (file, bytes) in convert(from, &keep, name).map_err(|e| format!("{name}: {e}"))? {
                if done.lock().map_err(|e| e.to_string())?.insert(file.clone()) {
                    write(&to.join(&file), bytes).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    };
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        let all: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
        all.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a thread stopped".into())))
    })?;
    fs::write(to.join(MARK), "Made by `cargo xtask phone`.\n")?;
    let mut files: Vec<String> = done.into_inner()?.into_iter().collect();
    files.push(MARK.into());
    files.push(shaders::put(to)?);
    files.extend(drawn::put(to)?);
    Ok(files)
}

pub fn run(from: &Path, to: &Path) -> Result {
    let files = make(from, to, &util::files(from)?)?;
    let bytes: u64 = files.iter().filter_map(|f| fs::metadata(to.join(f)).ok()).map(|m| m.len()).sum();
    println!("{} files, {:.1} MB in {}", files.len(), bytes as f64 / 1e6, to.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_threads_may_pack_the_same_picture() {
        let keep = std::env::temp_dir().join(format!("fairwhirl-kept-{}", std::process::id()));
        fs::create_dir_all(&keep).unwrap();
        for round in 0..40u8 {
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| kept(&keep, &[&[round]], 4, || Ok(Packed::new(&[9; 64], 4, 4, true))).unwrap());
                }
            });
        }
        fs::remove_dir_all(keep).unwrap();
    }

    #[test]
    fn ordered_faces_stay_the_same_faces() {
        // A sheet of 20 by 20 squares with its faces in a scattered order.
        let faces: Vec<[u32; 3]> = (0..400)
            .flat_map(|i| {
                let a = i / 20 * 21 + i % 20;
                [[a, a + 1, a + 21], [a + 1, a + 22, a + 21]]
            })
            .collect();
        let index: Vec<u32> = (0..800).flat_map(|i| faces[i * 307 % 800]).collect();
        let shaded = |index: &[u32]| {
            let mut kept = std::collections::VecDeque::new();
            for v in index {
                if !kept.iter().take(16).any(|k| k == v) {
                    kept.push_front(*v);
                }
            }
            kept.len()
        };
        let made = order(&index);
        let set = |index: &[u32]| index.chunks(3).map(<[u32]>::to_vec).collect::<BTreeSet<_>>();
        assert_eq!((made.len(), set(&made)), (2400, set(&index)));
        assert!(shaded(&index) > 1800 && shaded(&made) < 700, "{} {}", shaded(&index), shaded(&made));
    }

    #[test]
    fn corners_follow_the_faces() {
        // Five corners, of which the faces use three; side by side with a second list of another size.
        let (mut bin, spots) = (vec![], [0.0f32, 1.0, 2.0, 3.0, 4.0]);
        spots.iter().for_each(|x| [*x, x * 2.0, 0.5, x * 10.0].iter().for_each(|f| bin.extend(f.to_le_bytes())));
        [4u16, 1, 3].iter().for_each(|i| bin.extend(i.to_le_bytes()));
        let list = |from: u32, kind: &str| json!({ "bufferView": 0, "byteOffset": from, "componentType": 5126, "count": 5, "type": kind });
        let json = json!({
            "bufferViews": [{ "byteLength": 80, "byteStride": 16 }, { "byteOffset": 80, "byteLength": 6 }],
            "accessors": [list(0, "VEC3"), list(12, "SCALAR"), { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "_X": 1 }, "indices": 2 }] }],
        });
        let mut m = Model { json, bin };
        m.gather();
        assert_eq!((&m.json["accessors"][0]["count"], &m.json["accessors"][1]["count"]), (&json!(3), &json!(3)));
        assert_eq!(m.bin[80..], [0, 0, 1, 0, 2, 0]);
        let floats: Vec<f32> = m.bin[..48].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        assert_eq!(floats, [4.0, 8.0, 0.5, 40.0, 1.0, 2.0, 0.5, 10.0, 3.0, 6.0, 0.5, 30.0]);
    }

    #[test]
    fn close_corners_become_one() {
        // A big square of two triangles whose shared corners lie a little apart, and a tiny triangle.
        let at =
            [[0.0f32, 0.0], [4.0, 0.0], [4.0, 4.0], [0.01, 0.0], [4.01, 4.0], [0.0, 4.0], [2.0, 2.0], [2.01, 2.0], [2.0, 2.01]];
        let mut bin: Vec<u8> = at.iter().flat_map(|p| [p[0], 0.0, p[1]]).flat_map(f32::to_le_bytes).collect();
        bin.extend(at.iter().flat_map(|_| [0.0f32, 1.0, 0.0]).flat_map(f32::to_le_bytes));
        bin.extend((0..9u16).flat_map(u16::to_le_bytes));
        let list = |v: usize, n: u32, t: &str| json!({ "bufferView": v, "componentType": n, "count": 9, "type": t });
        let json = json!({
            "bufferViews": [{ "byteLength": 108 }, { "byteOffset": 108, "byteLength": 108 }, { "byteOffset": 216, "byteLength": 18 }],
            "accessors": [list(0, 5126, "VEC3"), list(1, 5126, "VEC3"), list(2, 5123, "SCALAR")],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "NORMAL": 1 }, "indices": 2 }] }],
        });
        let mut m = Model { json, bin };
        m.thin(0.25, false).unwrap();
        let p = m.json["meshes"][0]["primitives"][0].clone();
        let count = |i: &Value| m.json["accessors"][i.as_u64().unwrap() as usize]["count"].clone();
        assert_eq!((count(&p["attributes"]["POSITION"]), count(&p["indices"])), (json!(4), json!(6)));
        assert_eq!(m.bin.len(), 4 * 24 + 12);
    }

    #[test]
    fn a_model_gives_up_its_pictures() {
        let bin = [[1u8; 8], [7; 8], [2; 8]].concat();
        let view = |at: usize| json!({ "buffer": 0, "byteOffset": at, "byteLength": 8 });
        let json = json!({
            "buffers": [{ "byteLength": 24 }],
            "bufferViews": [view(0), view(8), view(16)],
            "accessors": [
                { "bufferView": 0 },
                { "bufferView": 2, "sparse": { "indices": { "bufferView": 0 }, "values": { "bufferView": 2 } } },
            ],
            "images": [{ "bufferView": 1, "mimeType": "image/png" }],
            "textures": [{ "source": 0 }],
            "materials": [{ "name": "skin", "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
        });
        let mut m = Model::read(&Model { json, bin }.write().unwrap()).unwrap();
        assert!(m.skin().contains(&0));
        assert_eq!(m.pictures(), [(0, vec![7; 8])]);
        assert_eq!(m.bin, [[1u8; 8], [2; 8]].concat());
        let a = &m.json["accessors"][1];
        assert_eq!((&a["bufferView"], &a["sparse"]["values"]["bufferView"]), (&json!(1), &json!(1)));
        assert_eq!(a["sparse"]["indices"]["bufferView"], 0);
        assert_eq!(m.json["bufferViews"][1]["byteOffset"], 8);
    }
}
