// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask phone FROM TO`: the asset bundle for phones. The names stay, the pictures become
//! smaller and are packed in the way phone graphics chips read them, so that a hole fits in memory.

use crate::{
    Result, drawn, far,
    fewer::{Shape, WAYS, Way},
    join,
    seen::{Album, Face},
    shaders, strong,
    util::{self, read, sha256, write},
};
use fairwhirl_content::course::file_name;
use fairwhirl_texels::{Packed, halve, most};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Tells the game that this is the bundle for phones.
pub const MARK: &str = "phone.txt";
/// Names of all files.
const LIST: &str = "files.txt";
/// Raise this when pictures of the same settings come out differently.
const VERSION: u8 = 1;
/// Side of the pictures that the ground is made of.
const GROUND: u32 = 512;
/// What one stands on has one more level in a file of its own, for phones with enough memory.
const TOP: u32 = 1024;
const NEAR: [&str; 5] = ["fairway", "rough", "green", "sand", "sand_smooth"];

/// Buildings that are only seen from far away.
const FAR: [&str; 5] = ["_lod1", "village_a", "village_b", "village_white", "town_"];
/// Their windows are single faces laid on the wall. The far versions are light as they are and stay whole.
const LIGHT: [&str; 2] = ["village/villa_", "village/garage_"];
/// They bring their plainest shape in a file of its own, and it is off by so many millimetres: the tiles and the caps of a roof.
const PLAINEST: u32 = 200;
/// Far versions that `tools/village/far.py` made: few faces, and all the rest on a picture. Where a house has a finer
/// far version too, the file says from when on it is as good (`off`).
const PAINTED: &str = "painted_";

fn light(name: &str) -> bool {
    name.contains("_lod1") && LIGHT.iter().any(|f| name.starts_with(f))
}

fn painted(m: &Model) -> bool {
    m.json["materials"].as_array().into_iter().flatten().any(|m| m["name"].as_str().is_some_and(|n| n.starts_with(PAINTED)))
}

/// The share of triangles that a part of a model keeps where it is not worth more, see `simpler`.
/// A golfer is no more than 250 pixels tall on the phones that get these.
fn share(name: &str, part: &str) -> f32 {
    match name.split_once('/').map_or("", |n| n.0) {
        "people" if ["brows", "lashes", "eyes", "mouth", "moustache"].contains(&part) => 0.5,
        "people" if part == "skin" => 0.35,
        "people" => 0.25,
        "village" if light(name) => 1.0,
        "village" if FAR.iter().any(|f| name.contains(f)) => 0.4,
        "village" => 0.7,
        "props" if name.contains("_lod1") => 0.4,
        _ => 1.0,
    }
}

/// How to make a model simpler.
#[derive(Clone, Copy)]
struct Care {
    /// Side of the pictures it is judged by.
    side: usize,
    /// What a thousand corners more have to be worth, as a share of what one sees.
    dear: f32,
    /// Whether pieces that nobody can see may go.
    hidden: bool,
    /// Share of the corners that may stay. Pieces of which one sees least go first.
    most: f32,
    /// Whether slender pieces become bars, for copies that are only shown from far away.
    bars: bool,
    /// Whether each piece may be made simpler in its own way.
    pieces: bool,
}

/// With `copy` the model was made here for far away, and nothing has to stay as it was.
fn care(name: &str, copy: bool) -> Care {
    let people = name.starts_with("people/");
    // Dozens of spectators stand on a hole, but only one golfer.
    let many = name.contains("/fan_") || name.contains("/guest_");
    let most = match name.split_once('/').map_or("", |n| n.0) {
        "village" if name.contains("clubhouse_lod1") => 0.5,
        "village" if copy => 0.62,
        "village" if FAR.iter().any(|f| name.contains(f)) => 0.7,
        "props" if copy => 0.2,
        _ => 1.0,
    };
    let dear = if many { 0.15 } else { 0.006 };
    Care { side: if people { 220 } else { 400 }, dear, hidden: !people, most, bars: copy, pieces: many }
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

/// What was made before, by the sums of all that it is made from, because packing takes minutes.
struct Kept {
    dir: PathBuf,
    /// Files of this run. The others are of no use any more.
    used: Mutex<BTreeSet<PathBuf>>,
}

impl Kept {
    /// Never inside of a bundle, or it would be a part of the app.
    fn new() -> Result<Self> {
        let named = std::env::var_os("FAIRWHIRL_KEPT").map(PathBuf::from);
        let dir = named.map_or_else(|| Ok(util::target_dir()?.join("phone-kept")), Ok::<_, Box<dyn std::error::Error>>)?;
        Ok(Self { dir, used: Mutex::default() })
    }

    fn get(&self, parts: &[&[u8]], make: impl FnOnce() -> Result<Option<Vec<u8>>>) -> Result<Option<Vec<u8>>> {
        let mut sum = Sha256::new();
        for p in parts {
            sum.update((p.len() as u64).to_le_bytes());
            sum.update(p);
        }
        let file = self.dir.join(format!("{:x}", sum.finalize()));
        self.used.lock().map_err(|e| e.to_string())?.insert(file.clone());
        if let Ok(b) = fs::read(&file) {
            return Ok(Some(b));
        }
        let Some(b) = make()? else { return Ok(None) };
        fs::create_dir_all(&self.dir)?;
        // Another program or thread may write the same file at this moment.
        let part = file.with_extension(format!("{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::write(&part, &b)?;
        fs::rename(&part, &file)?;
        Ok(Some(b))
    }

    /// Drops what this run did not ask for.
    fn tidy(&self) -> Result {
        let used = self.used.lock().map_err(|e| e.to_string())?;
        for f in fs::read_dir(&self.dir).into_iter().flatten() {
            let f = f?.path();
            if !used.contains(&f) {
                fs::remove_file(f)?;
            }
        }
        Ok(())
    }
}

/// How a picture is packed.
#[derive(Clone, Copy)]
struct How {
    /// The longest side.
    most: u32,
    /// By all layouts of a block, for what is near.
    strong: bool,
    /// Numbers and not colours.
    plain: bool,
}

impl How {
    fn of(name: &str, most: u32) -> Self {
        let own = name.rsplit_once('.').map_or(name, |n| n.0);
        Self { most, strong: strong::near(name), plain: own.ends_with("_n") }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.most.to_le_bytes().to_vec();
        out.extend([VERSION, self.strong as u8, self.plain as u8]);
        out
    }

    fn pack(&self, px: &[u8], w: u32, h: u32, leaves: bool) -> Option<Vec<u8>> {
        let p = if self.strong { strong::pack(px, w, h, leaves, self.plain) } else { Packed::new(px, w, h, leaves) };
        p.map(|p| p.write())
    }
}

fn pack(keep: &Kept, bytes: &[u8], how: How) -> Result<Vec<u8>> {
    let made = keep.get(&[bytes, &how.bytes()], || {
        let (px, w, h) = shrink(plain(bytes)?, how.most);
        Ok(how.pack(&px, w, h, true))
    })?;
    Ok(made.unwrap_or_else(|| bytes.to_vec()))
}

/// Slope, roughness and hollows of a kind of ground in one picture, as `land.rs` would pack them.
fn relief(keep: &Kept, n: &[u8], r: &[u8], most: u32) -> Result<Vec<u8>> {
    let how = How { most, strong: true, plain: true };
    let made = keep.get(&[n, r, &how.bytes()], || {
        let ((n, w, h), (r, rw, rh)) = (shrink(plain(n)?, most), shrink(plain(r)?, most));
        if (w, h) != (rw, rh) {
            return Err("relief and roughness differ in size".into());
        }
        let px: Vec<u8> = n.chunks_exact(4).zip(r.chunks_exact(4)).flat_map(|(n, r)| [n[0], n[1], r[1], r[0]]).collect();
        Ok(how.pack(&px, w, h, true))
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

/// One list of triangles of a model.
struct Part {
    /// Its number, where its bytes begin, and how many each index has.
    list: u64,
    from: usize,
    wide: usize,
    share: f32,
    both: bool,
    /// The faces, all of them or after `simpler` those that stay.
    index: Vec<u32>,
    shape: Option<Shape>,
}

/// Where nothing else helps, a part keeps more triangles.
const MORE: [f32; 4] = [1.0, 1.2, 1.45, 1.8];

/// A piece that makes up more of what one sees stays in any case.
const CLEAR: f32 = 0.004;

fn corners(few: &[Vec<u32>]) -> f32 {
    few.iter().flatten().collect::<BTreeSet<_>>().len() as f32
}

/// Leaves out triangles in the way that one sees least of.
fn simpler(parts: &mut [Part], care: Care) {
    if parts.iter().all(|p| p.share >= 1.0) {
        return;
    }
    struct Made {
        few: Vec<Vec<u32>>,
        faces: Vec<Face>,
    }
    let place = |v: [f32; 3], _: bool| v;
    let (mut first, mut firsts, mut all) = (0, vec![], vec![]);
    for p in parts.iter() {
        let Some(s) = &p.shape else { return };
        let few = s.pieces();
        firsts.push(first);
        let faces = s.faces(first, &place, p.both, &few);
        first += few.len();
        all.push(Made { few, faces });
    }
    let whole = Album::new(care.side, all.iter().flat_map(|a| &a.faces));
    if care.hidden {
        let seen = whole.shows();
        for (a, first) in all.iter_mut().zip(&firsts) {
            (a.few.iter_mut().enumerate()).filter(|(k, _)| !seen.contains(&((first + k) as u16))).for_each(|(_, p)| p.clear());
            a.faces.retain(|f| seen.contains(&f.part));
        }
    }
    let made = |k: usize, way: &Way, more: f32| {
        let (p, s) = (&parts[k], parts[k].shape.as_ref()?);
        let few = s.fewer(&all[k].few, (p.share * more).min(1.0), way);
        Some(Made { faces: s.faces(firsts[k], &place, p.both, &few), few })
    };
    // Everything the usual way first, then each part the best way.
    let mut now: Vec<Option<Made>> = (0..parts.len()).map(|k| made(k, &WAYS[0], 1.0).filter(|_| parts[k].share < 1.0)).collect();
    for k in 0..parts.len() {
        let Some(usual) = now[k].take() else { continue };
        let others =
            whole.like((0..parts.len()).filter(|o| *o != k).flat_map(|o| now[o].as_ref().map_or(&all[o].faces, |n| &n.faces)));
        let least = corners(&usual.few);
        let (mut best, mut kept) = (f32::MAX, usual);
        for (way, more) in WAYS.iter().flat_map(|w| MORE.map(|m| (w, m))) {
            let Some(new) = made(k, way, more) else { continue };
            // More corners than usual have to be worth it.
            let off = whole.apart(&others, new.faces.iter()) + care.dear * (corners(&new.few) - least) / 1000.0;
            if off < best {
                (best, kept) = (off, new);
            }
        }
        if care.pieces {
            // Then each piece of its own: a leg needs other things than a head.
            for n in 0..all[k].few.len() {
                let (whole_piece, part) = (std::slice::from_ref(&all[k].few[n]), (firsts[k] + n) as u16);
                if whole_piece[0].len() < 40 * 3 {
                    continue;
                }
                let own = |f: &&Face| f.part != part;
                let others = whole.like(
                    ((0..parts.len()).filter(|o| *o != k).flat_map(|o| now[o].as_ref().map_or(&all[o].faces, |n| &n.faces)))
                        .chain(kept.faces.iter().filter(own)),
                );
                let least = corners(&kept.few[n..=n]);
                let mut best = whole.apart(&others, kept.faces.iter().filter(|f| f.part == part));
                for (way, more) in WAYS.iter().flat_map(|w| MORE.map(|m| (w, m))) {
                    let Some(s) = &parts[k].shape else { continue };
                    let few = s.fewer(whole_piece, (parts[k].share * more).min(1.0), way);
                    let faces = s.faces(part as usize, &place, parts[k].both, &few);
                    let off = whole.apart(&others, faces.iter()) + care.dear * (corners(&few) - least) / 1000.0;
                    if off < best {
                        best = off;
                        kept.faces.retain(|f| f.part != part);
                        kept.faces.extend(faces);
                        kept.few[n] = few.concat();
                    }
                }
            }
        }
        now[k] = Some(kept);
    }
    let before: f32 = all.iter().map(|a| corners(&a.few)).sum();
    for (k, n) in now.into_iter().enumerate() {
        if let Some(n) = n {
            all[k] = n;
        }
    }
    let mut much = all.iter().map(|a| corners(&a.few)).sum::<f32>() - before * care.most;
    if much > 0.0 {
        let faces: Vec<Face> = all.iter_mut().flat_map(|a| std::mem::take(&mut a.faces)).collect();
        let worth = whole.worth(&faces);
        let clear = worth.values().sum::<f32>() * CLEAR;
        let mut order: Vec<(f32, f32, usize, usize)> = vec![];
        for (k, a) in all.iter().enumerate() {
            for (n, p) in a.few.iter().enumerate().filter(|p| !p.1.is_empty()) {
                let own = corners(std::slice::from_ref(p));
                let sight = worth.get(&((firsts[k] + n) as u16)).copied().unwrap_or(0.0);
                if sight < clear {
                    order.push((sight / own, own, k, n));
                }
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, own, k, n) in order {
            if own < much + 40.0 {
                much -= own;
                all[k].few[n].clear();
            }
            if much <= 0.0 {
                break;
            }
        }
    }
    for (k, p) in parts.iter_mut().enumerate() {
        p.index = all[k].few.concat();
        if p.index.is_empty() {
            // A list without any faces is not allowed.
            p.index = vec![0; 3];
        }
    }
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

    /// Bytes of the entry `n` of a list, and its kind of number.
    fn list(&self, i: &Value) -> Option<(Vec<&[u8]>, u64)> {
        let a = &self.json["accessors"][i.as_u64()? as usize];
        let v = &self.json["bufferViews"][a["bufferView"].as_u64()? as usize];
        let kind = a["componentType"].as_u64()?;
        let one = [(5121, 1), (5123, 2), (5125, 4), (5126, 4)].iter().find(|k| k.0 == kind)?.1;
        let many = ["SCALAR", "VEC2", "VEC3", "VEC4"].iter().position(|t| a["type"] == *t)? + 1;
        let from = (v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let step = v["byteStride"].as_u64().map_or(one * many, |s| s as usize);
        let all = (0..a["count"].as_u64()? as usize).map(|n| self.bin.get(from + n * step..from + n * step + one * many));
        Some((all.collect::<Option<_>>()?, kind))
    }

    /// Puts a corner somewhere else.
    fn put(&mut self, i: &Value, n: usize, to: [f32; 3]) {
        let a = &self.json["accessors"][i.as_u64().unwrap_or(0) as usize];
        let v = &self.json["bufferViews"][a["bufferView"].as_u64().unwrap_or(0) as usize];
        let from = v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
        let at = from as usize + n * v["byteStride"].as_u64().unwrap_or(12) as usize;
        if let Some(b) = self.bin.get_mut(at..at + 12) {
            b.chunks_exact_mut(4).zip(to).for_each(|(b, x)| b.copy_from_slice(&x.to_le_bytes()));
        }
    }

    pub fn floats<const N: usize>(&self, i: &Value) -> Option<Vec<[f32; N]>> {
        let (all, _) = self.list(i).filter(|l| l.1 == 5126)?;
        let one = |b: &[u8]| -> Option<[f32; N]> {
            let mut out = [0.0; N];
            out.iter_mut().zip(b.chunks_exact(4)).for_each(|(o, b)| *o = f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            (b.len() == N * 4).then_some(out)
        };
        all.into_iter().map(one).collect()
    }

    /// Colours of corners, 0 to 1.
    pub fn colours(&self, i: &Value) -> Option<Vec<[f32; 3]>> {
        let (all, kind) = self.list(i)?;
        let one = |b: &[u8]| -> [f32; 3] {
            std::array::from_fn(|c| match kind {
                5121 => b[c] as f32 / 255.0,
                5123 => u16::from_le_bytes([b[c * 2], b[c * 2 + 1]]) as f32 / 65535.0,
                _ => f32::from_le_bytes([b[c * 4], b[c * 4 + 1], b[c * 4 + 2], b[c * 4 + 3]]),
            })
        };
        Some(all.into_iter().map(one).collect())
    }

    /// The name of the bone that each corner follows most.
    pub fn bones(&self, attributes: &Value) -> Option<Vec<String>> {
        let ((joints, kind), weights) = (self.list(&attributes["JOINTS_0"])?, self.floats::<4>(&attributes["WEIGHTS_0"])?);
        let names: Vec<&str> = (self.json["skins"][0]["joints"].as_array()?.iter())
            .map(|j| self.json["nodes"][j.as_u64().unwrap_or(0) as usize]["name"].as_str().unwrap_or(""))
            .collect();
        let wide = if kind == 5121 { 1 } else { 2 };
        let most = |(b, w): (&[u8], &[f32; 4])| {
            let k = (0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap_or(0) * wide;
            let j = if wide == 1 { b[k] as usize } else { u16::from_le_bytes([b[k], b[k + 1]]) as usize };
            names.get(j).unwrap_or(&"").to_string()
        };
        Some(joints.into_iter().zip(&weights).map(most).collect())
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

    /// Puts the faces in a good order. A copy for far away loses those that one hardly sees. In the other models
    /// they stay, and a second list has the rest: `few` of `extras`, which the game takes on simple phones.
    fn sort(&mut self, share: impl Fn(&str) -> f32, care: Care) {
        let place = |j: &Value, i: u64| -> Option<(usize, usize, u64)> {
            let a = &j["accessors"][i as usize];
            let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap_or(0) as usize];
            let from = v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
            a.get("sparse").is_none().then_some((from as usize, a["count"].as_u64()? as usize, a["componentType"].as_u64()?))
        };
        let j = &self.json;
        let parts = j["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array().into_iter().flatten());
        let lists: BTreeMap<u64, (Value, String)> = parts
            .filter(|p| p["mode"].as_u64().unwrap_or(4) == 4)
            .filter_map(|p| {
                let paint = &j["materials"][p["material"].as_u64().unwrap_or(0) as usize]["name"];
                Some((p["indices"].as_u64()?, (p.clone(), paint.as_str().unwrap_or("").to_string())))
            })
            .collect();
        let mut parts = vec![];
        for (i, (part, paint)) in lists {
            let Some((from, count, kind)) = place(&self.json, i) else { continue };
            let wide = match kind {
                5123 => 2,
                5125 => 4,
                _ => continue,
            };
            let Some(bytes) = self.bin.get(from..from + count / 3 * 3 * wide) else { continue };
            let index: Vec<u32> = bytes.chunks_exact(wide).map(|b| b.iter().rev().fold(0, |n, b| n << 8 | *b as u32)).collect();
            let both = part["material"].as_u64().is_some_and(|m| self.json["materials"][m as usize]["doubleSided"] == true);
            let mut shape = Shape::of(self, &part, index.clone());
            let mut index = index;
            if care.bars
                && !both
                && let Some(s) = &mut shape
            {
                for (n, to) in s.bars() {
                    self.put(&part["attributes"]["POSITION"], n, to);
                }
                index = s.index.clone();
            }
            parts.push(Part { list: i, from, wide, share: share(&paint), both, shape, index });
        }
        let whole: Vec<Vec<u32>> = parts.iter().map(|p| p.index.clone()).collect();
        simpler(&mut parts, care);
        for (p, whole) in parts.into_iter().zip(whole) {
            let few = order(&p.index);
            let all = if care.bars || few.len() >= whole.len() { few.clone() } else { order(&whole) };
            for (b, n) in self.bin[p.from..].chunks_exact_mut(p.wide).zip(&all) {
                b.copy_from_slice(&n.to_le_bytes()[..p.wide]);
            }
            self.json["accessors"][p.list as usize]["count"] = json!(all.len());
            if all.len() > few.len() {
                self.second(p.list, &few, p.wide);
            }
        }
    }

    /// Adds a list of faces beside one that is there.
    fn second(&mut self, list: u64, few: &[u32], wide: usize) {
        let kind = self.json["accessors"][list as usize]["componentType"].clone();
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        let from = self.bin.len();
        self.bin.extend(few.iter().flat_map(|n| n.to_le_bytes().into_iter().take(wide)));
        let mut add = |what: &str, v: Value| {
            let all = self.json[what].as_array_mut().map(|a| {
                a.push(v);
                a.len() - 1
            });
            json!(all)
        };
        let view = add("bufferViews", json!({ "buffer": 0, "byteOffset": from, "byteLength": few.len() * wide }));
        let new = add("accessors", json!({ "bufferView": view, "componentType": kind, "count": few.len(), "type": "SCALAR" }));
        for p in self.json["meshes"].as_array_mut().into_iter().flatten().flat_map(|m| m["primitives"].as_array_mut()).flatten() {
            if p["indices"] == list {
                p["extras"] = json!({ "few": [new, 0] });
            }
        }
        self.json["buffers"] = json!([{ "byteLength": self.bin.len() }]);
    }

    /// Puts the corners in the order in which the faces ask for them and drops those that no face
    /// needs any more, so that a graphics card reads as little memory as possible.
    pub fn gather(&mut self) {
        let mut parts = vec![];
        for p in self.json["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array()).flatten() {
            let more = p["targets"].as_array().into_iter().flatten();
            let lists = more.chain([&p["attributes"]]).filter_map(Value::as_object).flat_map(|o| o.values());
            let faces: Vec<u64> = [&p["extras"]["few"][0], &p["indices"]].iter().filter_map(|i| i.as_u64()).collect();
            parts.push((faces, lists.filter_map(Value::as_u64).collect::<BTreeSet<_>>()));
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
            // The short list comes first, and what it needs as well.
            let faces = index.iter().map(|i| Some((*i, list(*i)?))).collect::<Option<Vec<_>>>();
            let Some(faces) = faces.filter(|f| alone && !f.is_empty()) else { continue };
            let Some(places) = lists.iter().map(|a| list(*a)).collect::<Option<Vec<_>>>() else { continue };
            jobs.push((faces, lists.iter().copied().zip(places).collect::<Vec<_>>()));
        }
        for (faces, lists) in jobs {
            if faces.iter().any(|(_, [.., wide, step])| step != wide) {
                continue;
            }
            let (mut place, mut kept) = (BTreeMap::new(), vec![]);
            for (n, (_, [from, count, wide, _])) in faces.iter().enumerate() {
                for b in self.bin[*from..from + count * wide].chunks_exact_mut(*wide) {
                    let old = b.iter().rev().fold(0, |n, b| n << 8 | *b as usize);
                    let new = *place.entry(old).or_insert_with(|| {
                        kept.push(old);
                        kept.len() - 1
                    });
                    b.copy_from_slice(&(new as u32).to_le_bytes()[..*wide]);
                }
                if n == 0 && faces.len() > 1 {
                    self.corners_of(faces[0].0, kept.len());
                }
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

    /// Notes how many corners a short list needs.
    fn corners_of(&mut self, list: u64, n: usize) {
        for p in self.json["meshes"].as_array_mut().into_iter().flatten().flat_map(|m| m["primitives"].as_array_mut()).flatten() {
            if p["extras"]["few"][0] == list {
                p["extras"]["few"][1] = json!(n);
            }
        }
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
                        .is_some(),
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
fn model(from: &Path, keep: &Kept, name: &str, bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let m = Model::read(bytes)?;
    let folder = name.rsplit_once('/').map_or("", |n| n.0);
    // All that has a say in what comes out.
    let beside: Vec<Vec<u8>> = (m.json["images"].as_array().into_iter().flatten())
        .filter_map(|i| i["uri"].as_str())
        .map(|f| read(&from.join(folder).join(f)))
        .collect::<Result<_>>()?;
    // A plainer shape beside it may become a part of it.
    let plainer = fs::read(from.join(far_name(name))).unwrap_or_default();
    let next = from.join(name.replace(".glb", "_lod1.glb")).exists();
    let how = [next as u8, far_copy(from, name, &m) as u8, VERSION];
    let mut parts: Vec<&[u8]> = vec![name.as_bytes(), bytes, &how];
    parts.extend(CODE.map(str::as_bytes));
    parts.extend(beside.iter().map(Vec::as_slice));
    parts.push(&plainer);
    let made = keep.get(&parts, || Ok(Some(tie(&models(from, keep, name, m)?))))?;
    // Its pictures are inside, so files of their own are dropped, and a model that changes packs them again.
    untie(&made.unwrap_or_default()).ok_or_else(|| "what was kept is broken".into())
}

/// Files with their names as one.
fn tie(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![];
    for (name, bytes) in files {
        for part in [name.as_bytes(), bytes] {
            out.extend((part.len() as u64).to_le_bytes());
            out.extend(part);
        }
    }
    out
}

fn untie(mut all: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut out = vec![];
    while !all.is_empty() {
        let mut part = || {
            let (len, rest) = all.split_at_checked(8)?;
            let (own, rest) = rest.split_at_checked(u64::from_le_bytes(len.try_into().ok()?) as usize)?;
            all = rest;
            Some(own.to_vec())
        };
        out.push((String::from_utf8(part()?).ok()?, part()?));
    }
    Some(out)
}

/// The code that makes models simpler and says how their pictures are packed: a new one makes all of them anew.
const CODE: [&str; 6] = [
    include_str!("phone.rs"),
    include_str!("fewer.rs"),
    include_str!("seen.rs"),
    include_str!("far.rs"),
    include_str!("join.rs"),
    include_str!("strong.rs"),
];

/// The plainest shape of a building, where there is a file with one, and how far it is off in millimetres.
fn plainest(from: &Path, name: &str) -> Result<Option<(u32, Model)>> {
    let file = from.join(far_name(name));
    if !file.exists() {
        return Ok(None);
    }
    let mut copy = Model::read(&read(&file)?)?;
    let off = copy.json["nodes"][0]["extras"]["off"].as_u64().map_or(PLAINEST, |o| o as u32);
    copy.gather();
    Ok(Some((off, copy)))
}

pub fn far_name(name: &str) -> String {
    name.replace("_lod1", "").replace(".glb", "_lod2.glb")
}

fn models(from: &Path, keep: &Kept, name: &str, mut m: Model) -> Result<Vec<(String, Vec<u8>)>> {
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
        out.push((format!("{folder}/{file}"), pack(keep, &b, How::of(name, most))?));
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
    const SHINE: &str = "tex/shine.jpg";
    let mut all = vec![];
    let mut further = vec![];
    if far {
        let copy = join::whole(&m, &paints, SHINE)?;
        all.push((name.replace(".glb", "_lod1.glb"), copy, true));
    }
    let mut plainer = vec![];
    if piece {
        // Another file takes over from some metres on.
        let next = far || from.join(name.replace(".glb", "_lod1.glb")).exists();
        if !next && !winged && !painted(&m) {
            plainer = far::copies(&m, &paints, SHINE, far::FAR, true)?;
        }
        if let Some((_, copy, _)) = all.first() {
            further = far::copies(copy, &paints, SHINE, far::FAR, false)?;
            if let Some(last) = plainest(from, name)? {
                further.retain(|p| p.0 < last.0);
                further.push(last);
            }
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
    if name.contains("_lod1")
        && let Some((off, mut copy)) = plainest(from, name)?
    {
        if light(name) {
            // Both have the one picture of all far houses.
            copy.json["images"] = m.json["images"].clone();
        }
        plainer.retain(|p| p.0 < off);
        plainer.push((off, copy));
    }
    all.push((name.to_string(), m, false));
    for (name, mut m, copy) in all {
        let whole = painted(&m);
        m.sort(|part| if whole { 1.0 } else { share(&name, part) }, care(&name, copy));
        m.gather();
        far::put_all(&mut m, std::mem::take(if name.ends_with("_lod1.glb") && far { &mut further } else { &mut plainer }));
        out.push((name, m.write()?));
    }
    Ok(out)
}

/// What becomes of one file.
fn convert(from: &Path, keep: &Kept, name: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let bytes = read(&from.join(name))?;
    let one = |b: Vec<u8>| Ok(vec![(name.to_string(), b)]);
    let picture = name.ends_with(".jpg") || name.ends_with(".png");
    let sky = name.strip_prefix("sky/");
    let ground = name.strip_prefix("ground/").and_then(|n| n.strip_suffix(".jpg"));
    match () {
        _ if name.ends_with("_lod2.glb") => Ok(vec![]),
        _ if name.ends_with(".glb") => model(from, keep, name, &bytes),
        // Pictures of the interface stay sharp, and these are read as numbers.
        _ if !picture || name.starts_with("cover/") || name.ends_with(".rgbe.png") => one(bytes),
        _ if name == "ground/noise.png" || name == "ground/waves_n.png" => one(bytes),
        _ if sky.is_some_and(|s| !s.ends_with("_low.jpg")) => Ok(vec![]),
        _ if let Some(g) = ground => match g.rsplit_once('_') {
            Some((kind, k @ ("c" | "n"))) => {
                let rough = if k == "n" { Some(read(&from.join(format!("ground/{kind}_r.jpg")))?) } else { None };
                let make = |most: u32| match &rough {
                    Some(r) => relief(keep, &bytes, r, most),
                    None => pack(keep, &bytes, How::of(name, most)),
                };
                let mut out = vec![(name.to_string(), make(GROUND)?)];
                if NEAR.contains(&kind) {
                    let mut top = Packed::read(&make(TOP)?).ok_or("this ground picture has an odd size")?;
                    top.blocks.truncate((top.width * top.height) as usize);
                    top.levels = 1;
                    out.push((name.replace("ground/", "ground/top/"), top.write()));
                }
                Ok(out)
            }
            Some((_, "r")) => Ok(vec![]),
            _ => one(bytes),
        },
        _ => {
            let loose = !name.contains("/tex/");
            one(pack(keep, &bytes, How::of(name, most(name, if loose { "loose" } else { "" })))?)
        }
    }
}

/// What becomes of some files, by name. They need not be in the bundle.
pub fn some(from: &Path, names: &[String]) -> Result<std::collections::BTreeMap<String, Vec<u8>>> {
    let keep = Kept::new()?;
    let next = AtomicUsize::new(0);
    let work = || -> std::result::Result<Vec<(String, Vec<u8>)>, String> {
        let mut out = vec![];
        while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
            out.extend(convert(from, &keep, name).map_err(|e| format!("{name}: {e}"))?);
        }
        Ok(out)
    };
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let all: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
        all.into_iter()
            .map(|t| t.join().unwrap_or_else(|_| Err("a thread stopped".into())))
            .collect::<std::result::Result<_, _>>()
    })?;
    Ok(all.into_iter().flatten().collect())
}

/// Writes the bundle for phones and returns its files.
pub fn make(from: &Path, to: &Path, names: &[String]) -> Result<Vec<String>> {
    let keep = Kept::new()?;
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
    keep.tidy()?;
    // An app cannot look into its folders.
    files.push(LIST.into());
    fs::write(to.join(LIST), files.join("\n"))?;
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
    fn many_threads_may_keep_the_same_and_the_rest_goes() {
        let dir = std::env::temp_dir().join(format!("fairwhirl-kept-{}", std::process::id()));
        let new = || Kept { dir: dir.clone(), used: Mutex::default() };
        let keep = new();
        for round in 0..40u8 {
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| keep.get(&[&[round]], || Ok(Some(vec![round; 99]))).unwrap());
                }
            });
        }
        let keep = new();
        assert_eq!(keep.get(&[&[7]], || Err("it is there".into())).unwrap(), Some(vec![7; 99]));
        // The same bytes in other parts are something else.
        assert_eq!(keep.get(&[&[7], &[]], || Ok(None)).unwrap(), None);
        keep.tidy().unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_come_out_as_they_went_in() {
        let files = vec![("a.glb".to_string(), vec![1, 2, 3]), ("tex/b.jpg".to_string(), vec![])];
        let tied = tie(&files);
        assert_eq!(untie(&tied), Some(files));
        assert_eq!(untie(&tied[..tied.len() - 1]), None);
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
    fn a_short_list_comes_first_and_the_whole_model_stays() {
        // A ball of 24 by 24 squares.
        let n = 24usize;
        let at = |i: usize, j: usize| {
            let (a, b) = (i as f32 / n as f32 * std::f32::consts::TAU, j as f32 / n as f32 * std::f32::consts::PI);
            [a.cos() * b.sin(), b.cos(), a.sin() * b.sin()]
        };
        let spots: Vec<[f32; 3]> = (0..=n).flat_map(|i| (0..=n).map(move |j| at(i, j))).collect();
        let faces: Vec<u16> = (0..n * n)
            .flat_map(|k| {
                let a = (k / n * (n + 1) + k % n) as u16;
                let b = a + n as u16 + 1;
                [a, a + 1, b, a + 1, b + 1, b]
            })
            .collect();
        let mut bin: Vec<u8> = spots.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        let long = bin.len();
        // A ball faces the way its corners lie.
        bin.extend_from_within(..);
        bin.extend(faces.iter().flat_map(|i| i.to_le_bytes()));
        let list = |v: usize, kind: u32, count: usize, t: &str| json!({ "bufferView": v, "componentType": kind, "count": count, "type": t });
        let view = |from: usize, len: usize| json!({ "buffer": 0, "byteOffset": from, "byteLength": len });
        let json = json!({
            "bufferViews": [view(0, long), view(long, long), view(long * 2, faces.len() * 2)],
            "accessors": [list(0, 5126, spots.len(), "VEC3"), list(1, 5126, spots.len(), "VEC3"), list(2, 5123, faces.len(), "SCALAR")],
            "materials": [{ "name": "top" }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "NORMAL": 1 }, "indices": 2, "material": 0 }] }],
        });
        let shape = |m: &Model, list: &Value| {
            let (at, faces) = (m.floats::<3>(&json!(0)).unwrap(), m.list(list).unwrap().0);
            let faces: Vec<[f32; 3]> = faces.iter().map(|b| at[u16::from_le_bytes([b[0], b[1]]) as usize]).collect();
            faces.chunks(3).map(|t| t.iter().map(|p| p.map(f32::to_bits)).collect::<BTreeSet<_>>()).collect::<BTreeSet<_>>()
        };
        let mut m = Model { json, bin };
        let before = shape(&m, &json!(2));
        m.sort(|part| share("people/somebody.glb", part), care("people/somebody.glb", false));
        m.gather();
        let p = m.json["meshes"][0]["primitives"][0].clone();
        assert_eq!(shape(&m, &p["indices"]), before);
        let few = m.list(&p["extras"]["few"][0]).unwrap().0;
        let most = few.iter().map(|b| u16::from_le_bytes([b[0], b[1]]) as u64).max().unwrap();
        assert_eq!(p["extras"]["few"][1], most + 1);
        assert!(few.len() * 2 < faces.len() && few.len() * 6 > faces.len(), "{} of {}", few.len(), faces.len());
        assert!(most < spots.len() as u64 / 2);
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
