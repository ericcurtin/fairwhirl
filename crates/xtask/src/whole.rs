// SPDX-License-Identifier: Apache-2.0
//! Puts into a packed course what the game does not have: models, pictures of the ground, far pictures.
//! One file for computers and one for phones, so that nobody fetches what he does not need.

use crate::{
    Result, assets, phone,
    util::{self, read},
};
use fairwhirl_content::course::{self, Source};
use fairwhirl_course::pack::{Luggage, squeeze, whole};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

/// The bundle with everything that courses may use: `FAIRWHIRL_ALL`.
fn all() -> Result<PathBuf> {
    let dir = std::env::var_os("FAIRWHIRL_ALL").ok_or("FAIRWHIRL_ALL has to name the folder with all models and pictures")?;
    Ok(PathBuf::from(dir).canonicalize()?)
}

/// Pictures that lie beside a model.
fn beside(name: &str, glb: &[u8]) -> Result<Vec<String>> {
    let len = glb.get(12..16).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + len).ok_or(format!("{name} is no model"))?)?;
    let folder = name.rsplit_once('/').map_or("", |n| n.0);
    let images = json["images"].as_array().into_iter().flatten();
    Ok(images.filter_map(|i| i["uri"].as_str()).map(|u| format!("{folder}/{u}")).collect())
}

/// The same PNG with its lines not packed by itself. The dots stay as they are, and xz makes less of it.
fn loose(png: &[u8]) -> Option<Vec<u8>> {
    let mut out = png.get(..8)?.to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        let mut sum = flate2::Crc::new();
        sum.update(kind);
        sum.update(data);
        out.extend([&(data.len() as u32).to_be_bytes(), kind, data, &sum.sum().to_be_bytes()].concat());
    };
    let (mut rest, mut lines) = (&png[8..], vec![]);
    while let [a, b, c, d, after @ ..] = rest {
        let n = u32::from_be_bytes([*a, *b, *c, *d]) as usize;
        let (kind, data) = (after.get(..4)?, after.get(4..4 + n)?);
        rest = after.get(8 + n..)?;
        if kind == b"IDAT" {
            lines.extend_from_slice(data);
            continue;
        }
        if kind == b"IEND" {
            let mut raw = vec![];
            flate2::read::ZlibDecoder::new(&lines[..]).read_to_end(&mut raw).ok()?;
            let mut to = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::none());
            to.write_all(&raw).ok()?;
            chunk(b"IDAT", &to.finish().ok()?);
        }
        chunk(kind, data);
    }
    Some(out)
}

/// The form of a picture that is the smallest when it is packed.
fn lightest(name: &str, bytes: Vec<u8>) -> Vec<u8> {
    let other = Some(name).filter(|n| n.ends_with(".png")).and_then(|_| loose(&bytes));
    match other {
        Some(o) if squeeze(&o).len() < squeeze(&bytes).len() => o,
        _ => bytes,
    }
}

/// What the game says that it needs for a course.
fn needed(file: &Path, id: &str, from: &Path) -> Result<BTreeSet<String>> {
    let work = std::env::temp_dir().join(format!("fairwhirl-whole-{}", std::process::id()));
    fs::create_dir_all(&work)?;
    fs::copy(file, work.join("one.fwcourse"))?;
    let done = Command::new(util::game()?)
        .args(["--files", id])
        .env("FAIRWHIRL_COURSES", &work)
        .env("FAIRWHIRL_DATA", work.join("data"))
        .env("FAIRWHIRL_ASSETS", from)
        .output()?;
    fs::remove_dir_all(&work).ok();
    if !done.status.success() {
        return Err(format!("the game does not know {id}: {}", String::from_utf8_lossy(&done.stderr)).into());
    }
    let mut out = BTreeSet::new();
    for name in String::from_utf8_lossy(&done.stdout).lines().filter(|l| l.contains('/')) {
        if name.ends_with(".glb") {
            out.extend(beside(name, &read(&from.join(name))?)?);
        }
        out.insert(name.to_string());
    }
    Ok(out)
}

/// The files that a course needs, out of a bundle that has them all.
pub fn wants(file: &Path, bundle: &Path) -> Result<BTreeSet<String>> {
    let c = course::on_shelf(Source::File(file.into()))?;
    needed(file, &c.id, &bundle.canonicalize()?)
}

/// The file for computers and the one for phones. `small` is the bundle for phones that the app has.
pub fn make(file: &Path, small: &Path) -> Result<[Vec<u8>; 2]> {
    let from = all()?;
    let c = course::on_shelf(Source::File(file.into()))?;
    if c.pack.as_ref().is_some_and(|p| p.files().next().is_some()) {
        return Err(format!("{} brings files along already, take the one that `course pack` writes", file.display()).into());
    }
    let land = read(file)?;
    let app: BTreeSet<String> = assets::names()?.into_iter().collect();
    let need = needed(file, &c.id, &from)?;
    let (leans, own): (Vec<String>, Vec<String>) = need.into_iter().partition(|n| app.contains(n));
    let files: Vec<(String, Vec<u8>)> = own.iter().map(|n| Ok((n.clone(), read(&from.join(n))?))).collect::<Result<_>>()?;
    let files: BTreeMap<String, Vec<u8>> = std::thread::scope(|s| {
        let all: Vec<_> = files.into_iter().map(|(n, b)| (n.clone(), s.spawn(move || lightest(&n, b)))).collect();
        all.into_iter().map(|(n, t)| Ok((n, t.join().map_err(|_| "a thread stopped")?))).collect::<Result<_>>()
    })?;
    let computer = Luggage { files, phone: false, leans: leans.clone(), made: vec![] };
    let there: BTreeSet<String> = util::files(small)?.into_iter().collect();
    // How pictures out of models are called changes with the way of packing, so a course brings all of its own.
    let mut small = own.clone();
    for name in own.iter().map(|n| phone::far_name(n)).filter(|n| n.ends_with(".glb") && from.join(n).exists()) {
        small.extend(beside(&name, &read(&from.join(&name))?)?.into_iter().filter(|n| !own.contains(n) && !there.contains(n)));
    }
    small.sort();
    small.dedup();
    let files = phone::some(&from, &small)?;
    let leans = leans.into_iter().filter(|n| there.contains(n)).collect();
    let made = files.keys().filter(|n| n.ends_with(".glb") && !own.contains(n)).cloned().collect();
    let phone = Luggage { files, phone: true, leans, made };
    for l in [&computer, &phone] {
        let bytes: usize = l.files.values().map(Vec::len).sum();
        println!(
            "  {}: brings {} files, {:.1} MB",
            if l.phone { "phones" } else { "computers" },
            l.files.len(),
            bytes as f64 / 1e6
        );
    }
    Ok([whole(land.clone(), &computer)?, whole(land, &phone)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loose_picture_has_the_same_dots() {
        let dots =
            image::RgbaImage::from_fn(70, 40, |x, y| image::Rgba([x as u8 * 3, y as u8 * 5, (x * y) as u8, 255 - y as u8]));
        let mut png = std::io::Cursor::new(vec![]);
        dots.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let png = png.into_inner();
        let other = loose(&png).unwrap();
        assert!(other.len() > png.len());
        assert_eq!(image::load_from_memory(&other).unwrap().into_rgba8(), dots);
        assert!(loose(b"short").is_none());
    }
}
