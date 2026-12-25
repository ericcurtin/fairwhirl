// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask phone FROM TO`: the asset bundle for phones. The names stay, the pictures become
//! smaller and are packed in the way phone graphics chips read them, so that a hole fits in memory.

use crate::{
    Result,
    util::{self, read, sha256, write},
};
use fairwhirl_texels::{Packed, halve};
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

/// The longest side a picture may have.
fn most(file: &str, use_: &str) -> u32 {
    let folder = file.split('/').next().unwrap_or_default();
    match (folder, use_) {
        ("sky", _) => 4096,
        ("people", _) if file.contains("/crowd_") || file.contains("/extra_") => 512,
        ("people", "skin") => 1024,
        ("plants", "loose") => 1024,
        ("rocks", _) => 1024,
        _ => 512,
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
    // Another program may write the same file at this moment.
    let part = file.with_extension(std::process::id().to_string());
    fs::write(&part, &b)?;
    fs::rename(&part, &file)?;
    Ok(Some(b))
}

fn pack(keep: &Path, bytes: &[u8], most: u32) -> Result<Vec<u8>> {
    let made = kept(keep, &[bytes], most, || {
        let (px, w, h) = shrink(plain(bytes)?, most);
        Ok(Packed::new(&px, w, h))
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
        Ok(Packed::new(&px, w, h))
    })?;
    made.ok_or_else(|| "this ground picture has an odd size".into())
}

struct Model {
    json: Value,
    bin: Vec<u8>,
}

impl Model {
    fn read(b: &[u8]) -> Result<Self> {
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

/// A model without its pictures, and the pictures.
fn model(keep: &Path, name: &str, bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut m = Model::read(bytes)?;
    let skin = m.skin();
    let folder = name.rsplit_once('/').map_or("", |n| n.0);
    let mut out = vec![];
    for (i, b) in m.pictures() {
        let most = most(name, if skin.contains(&(i as u64)) { "skin" } else { "" });
        // Some people share a picture.
        let file = format!("tex/{}_{most}.jpg", &sha256(&b)[..12]);
        out.push((format!("{folder}/{file}"), pack(keep, &b, most)?));
        m.json["images"][i] = json!({ "uri": file });
    }
    out.push((name.to_string(), m.write()?));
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
        _ if name.ends_with(".glb") => model(keep, name, &bytes),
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
