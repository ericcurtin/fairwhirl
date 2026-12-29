// SPDX-License-Identifier: Apache-2.0
//! The asset bundle: described by `assets.toml`, published as archives. New
//! and changed files go into a new archive, so that old commits still build.

use crate::{
    Result,
    util::{self, files, option, read, root, sha256},
};
use flate2::{Compression, GzBuilder, read::GzDecoder};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::Command,
};

/// Where archive number `n` is.
fn url(n: usize) -> String {
    format!("https://github.com/ericcurtin/fairwhirl/releases/download/assets-v{n}/fairwhirl-assets-v{n}.tar.gz")
}

#[derive(Deserialize, Default)]
struct Manifest {
    #[serde(default)]
    bundle: Vec<Bundle>,
    #[serde(default)]
    file: Vec<File>,
}

#[derive(Deserialize, Clone, Default)]
struct Bundle {
    url: String,
    sha256: String,
    bytes: u64,
}

#[derive(Deserialize, Clone, Default)]
struct File {
    path: String,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    bytes: u64,
    /// Number of the archive it is in, from 1. 0 is in none yet.
    #[serde(default)]
    pack: usize,
    author: String,
    licence: String,
    #[serde(default)]
    source: Vec<String>,
    made_by: Option<String>,
}

fn manifest() -> Result<Manifest> {
    Ok(toml::from_str(&fs::read_to_string(root().join("assets.toml"))?)?)
}

/// The names of all files that the app has.
pub fn names() -> Result<Vec<String>> {
    Ok(manifest()?.file.into_iter().map(|f| f.path).collect())
}

/// Whether a fresh copy of the repository can fetch the bundle.
pub fn downloads() -> Result<bool> {
    let m = manifest()?;
    let whole = m.bundle.iter().all(|b| b.sha256.len() == 64 && b.bytes > 0);
    Ok(whole && m.file.iter().all(|f| (1..=m.bundle.len()).contains(&f.pack)))
}

fn save(packs: &[Bundle], list: &[File]) -> Result {
    let q = |s: &str| toml::Value::from(s).to_string();
    let mut t = String::from(
        "# SPDX-License-Identifier: Apache-2.0\n# Files of the asset bundle. Written by `cargo xtask assets --write` and `cargo xtask bundle`.\n",
    );
    for b in packs {
        write!(t, "\n[[bundle]]\nurl = {}\nsha256 = {}\nbytes = {}\n", q(&b.url), q(&b.sha256), b.bytes)?;
    }
    for f in list {
        // The game reads the `path` lines, so keep each on a line of its own.
        write!(t, "\n[[file]]\npath = \"{}\"\nsha256 = \"{}\"\nbytes = {}\npack = {}\n", f.path, f.sha256, f.bytes, f.pack)?;
        let source: Vec<_> = f.source.iter().map(|s| q(s)).collect();
        write!(t, "author = {}\nlicence = {}\nsource = [{}]\n", q(&f.author), q(&f.licence), source.join(", "))?;
        if let Some(m) = &f.made_by {
            writeln!(t, "made_by = {}", q(m))?;
        }
    }
    util::write(&root().join("assets.toml"), t)
}

/// A path that stays inside the folder it is joined to.
fn safe(p: &str) -> bool {
    !p.is_empty()
        && !p.contains(['\\', '"', ':'])
        && Path::new(p).components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.')))
}

fn check(f: &File, bytes: &[u8]) -> Result {
    if !safe(&f.path) {
        return Err(format!("{}: bad path", f.path).into());
    }
    if bytes.len() as u64 != f.bytes || sha256(bytes) != f.sha256 {
        return Err(format!("{}: does not match assets.toml", f.path).into());
    }
    Ok(())
}

/// Checks a folder against the manifest. Says all that is wrong.
fn verify(dir: &Path, list: &[File]) -> Result {
    let bad: Vec<String> =
        list.iter().filter_map(|f| read(&dir.join(&f.path)).and_then(|b| check(f, &b)).err().map(|e| e.to_string())).collect();
    if bad.is_empty() { Ok(()) } else { Err(bad.join("\n").into()) }
}

pub fn run(args: &[String]) -> Result {
    if let Some(dir) = option(args, "--write") {
        return describe(Path::new(dir));
    }
    let m = manifest()?;
    if m.file.is_empty() {
        return Err("assets.toml lists no files".into());
    }
    let home = root().join("assets");
    let from = option(args, "--from").map(PathBuf::from);
    if args.iter().any(|a| a == "--check") {
        let dir = from.unwrap_or(home);
        verify(&dir, &m.file)?;
        println!("{}: {} files ok", dir.display(), m.file.len());
        return Ok(());
    }
    if from.is_none() && verify(&home, &m.file).is_ok() {
        println!("assets are up to date");
        return Ok(());
    }
    let fresh = root().join("assets.new");
    if fresh.exists() {
        fs::remove_dir_all(&fresh)?;
    }
    match from {
        Some(d) if d.is_dir() => {
            for f in &m.file {
                let bytes = read(&d.join(&f.path))?;
                check(f, &bytes)?;
                util::write(&fresh.join(&f.path), bytes)?;
            }
        }
        Some(d) => return Err(format!("{}: no such folder", d.display()).into()),
        None => {
            for (i, b) in m.bundle.iter().enumerate() {
                let list: Vec<File> = m.file.iter().filter(|f| f.pack == i + 1).cloned().collect();
                if !list.is_empty() {
                    unpack(&fetch(b)?, b, &list, &fresh)?;
                }
            }
            verify(&fresh, &m.file)?;
        }
    }
    if home.exists() {
        fs::remove_dir_all(&home)?;
    }
    fs::rename(&fresh, &home)?;
    println!("assets: {} files ready", m.file.len());
    Ok(())
}

/// The files to ship from a folder, checked against the manifest.
pub fn shipped(dir: &Path) -> Result<Vec<String>> {
    let m = manifest()?;
    verify(dir, &m.file)?;
    Ok(m.file.into_iter().map(|f| f.path).collect())
}

/// Downloads the archive with curl, which every supported system has.
fn fetch(b: &Bundle) -> Result<Vec<u8>> {
    if b.sha256.is_empty() {
        return Err("assets.toml has no archive yet, use --from".into());
    }
    let part = util::target_dir()?.join("assets.part");
    fs::create_dir_all(part.parent().ok_or("no target folder")?)?;
    println!("fetching {} ({:.0} MB)", b.url, b.bytes as f64 / 1e6);
    let secure = ["--proto", "=https", "--proto-redir", "=https", "--retry", "3"];
    util::run(Command::new("curl").args(["-fL", "--progress-bar"]).args(secure).arg("-o").arg(&part).arg(&b.url))?;
    let bytes = read(&part)?;
    fs::remove_file(&part)?;
    Ok(bytes)
}

fn unpack(archive: &[u8], b: &Bundle, list: &[File], to: &Path) -> Result {
    let got = sha256(archive);
    if got != b.sha256 {
        return Err(format!("archive sha256 is {got}, expected {}", b.sha256).into());
    }
    let mut want: BTreeMap<&str, &File> = list.iter().map(|f| (f.path.as_str(), f)).collect();
    for e in tar::Archive::new(GzDecoder::new(archive)).entries()? {
        let mut e = e?;
        let name = e.path()?.to_string_lossy().into_owned();
        // Files that were replaced or dropped later are still in the old archives.
        let Some(f) = want.remove(name.as_str()) else { continue };
        let mut bytes = Vec::with_capacity(f.bytes as usize);
        e.by_ref().take(f.bytes + 1).read_to_end(&mut bytes)?;
        check(f, &bytes)?;
        util::write(&to.join(&f.path), bytes)?;
    }
    match want.keys().next() {
        Some(p) => Err(format!("{p}: not in the archive").into()),
        None => Ok(()),
    }
}

/// `cargo xtask bundle DIR OUT`: packs the files that are in no archive yet.
/// The same files always give the same archive.
pub fn bundle(dir: &Path, out: &Path) -> Result {
    let mut m = manifest()?;
    verify(dir, &m.file)?;
    let new = |f: &File| f.pack == 0;
    if !m.file.iter().any(new) {
        return Err("every file is in an archive already".into());
    }
    let gz = GzBuilder::new().mtime(0).operating_system(255).write(Vec::new(), Compression::best());
    let mut tar = tar::Builder::new(gz);
    for f in m.file.iter().filter(|f| new(f)) {
        let bytes = read(&dir.join(&f.path))?;
        let mut h = tar::Header::new_ustar();
        h.set_path(&f.path)?;
        h.set_size(bytes.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(0);
        h.set_cksum();
        tar.append(&h, &bytes[..])?;
    }
    let bytes = tar.into_inner()?.finish()?;
    let n = m.bundle.len() + 1;
    let b = Bundle { url: url(n), sha256: sha256(&bytes), bytes: bytes.len() as u64 };
    let count = m.file.iter().filter(|f| new(f)).count();
    m.file.iter_mut().filter(|f| new(f)).for_each(|f| f.pack = n);
    let name = b.url.rsplit('/').next().unwrap_or("assets.tar.gz");
    let out = if out.extension().is_none() { out.join(name) } else { out.to_path_buf() };
    util::write(&out, &bytes)?;
    println!("{}: {count} files, {:.1} MB, sha256 {}", out.display(), b.bytes as f64 / 1e6, b.sha256);
    m.bundle.push(b);
    save(&m.bundle, &m.file)
}

/// Text of the game and its data, to see which files it names.
fn code() -> Result<String> {
    let mut all = String::new();
    for c in ["game", "content"] {
        let dir = root().join("crates").join(c);
        for f in files(&dir)?.iter().filter(|f| f.ends_with(".rs") || f.ends_with(".ron")) {
            all += &fs::read_to_string(dir.join(f))?;
        }
    }
    Ok(all)
}

/// The text of a JSON file, or of the JSON part of a model.
fn inner_text(bytes: &[u8]) -> String {
    let text = match (bytes.starts_with(b"glTF"), bytes.get(12..16)) {
        (true, Some(n)) => bytes.get(20..20 + u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize).unwrap_or_default(),
        _ => bytes,
    };
    String::from_utf8_lossy(text).into_owned()
}

/// The file, its stem, or its family (`rock` for `rock_c`) is named in the code.
fn named(code: &str, path: &str) -> bool {
    let stem = path.rsplit('/').next().and_then(|f| f.split('.').next()).unwrap_or(path);
    let family = stem.rsplit_once('_').map_or(stem, |s| s.0);
    [path, stem, family, &format!("{family}_")]
        .iter()
        .any(|n| code.contains(&format!("\"{n}\"")) || code.contains(&format!("/{n}")))
}

/// `cargo xtask assets --write DIR`: describes the bundle from the source lists.
fn describe(dir: &Path) -> Result {
    let mut known: BTreeMap<String, File> = BTreeMap::new();
    let tools = root().join("tools");
    for t in files(&tools)?.iter().filter(|f| f.ends_with("/sources.toml")) {
        let list: Manifest = toml::from_str(&fs::read_to_string(tools.join(t))?).map_err(|e| format!("tools/{t}: {e}"))?;
        for f in list.file {
            if let Some(f) = known.insert(f.path.clone(), f) {
                return Err(format!("{} is listed twice", f.path).into());
            }
        }
    }
    let left_out = fs::read_to_string(tools.join("packaging/leave_out.txt")).unwrap_or_default();
    let skip: Vec<&str> = left_out.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let skipped = |p: &str| skip.iter().any(|s| s.strip_suffix('*').map_or(p == *s, |s| p.starts_with(s)));
    let all = files(dir)?;
    let mut code = code()?;
    // Lists and models that are used name the files they need.
    for p in all.iter().filter(|p| p.ends_with(".json") || p.ends_with(".glb")) {
        let used = if p.ends_with(".json") { code.contains(p.as_str()) } else { named(&code, p) };
        if used && !skipped(p) {
            code += &inner_text(&read(&dir.join(p))?);
        }
    }
    // What a course in the bundle needs.
    let mut brought = BTreeSet::new();
    for p in all.iter().filter(|p| p.ends_with(".fwcourse")) {
        brought.insert(p.clone());
        brought.extend(crate::whole::wants(&dir.join(p), dir)?);
    }
    let (mut list, mut bare, mut unnamed) = (Vec::new(), Vec::new(), Vec::new());
    for p in all {
        if skipped(&p) {
            if named(&code, &p) {
                println!("left out, but the code seems to name it: {p}");
            }
            continue;
        }
        let bytes = read(&dir.join(&p))?;
        let mut f = known.get(&p).cloned().unwrap_or_default();
        if !safe(&p) {
            return Err(format!("{p}: bad file name").into());
        }
        if f.licence.is_empty() {
            bare.push(p.clone());
            f.author = "unknown".into();
            f.licence = "unknown".into();
        } else if f.licence != "CC0-1.0" && !(p.starts_with("courses/") && f.licence == "ODbL-1.0") {
            // A course may be made from an open map. The game names whose it is on the page of the course.
            return Err(format!("{p}: licence {} is not allowed", f.licence).into());
        }
        if !named(&code, &p) && !brought.contains(&p) {
            unnamed.push(p.clone());
        }
        (f.path, f.sha256, f.bytes) = (p, sha256(&bytes), bytes.len() as u64);
        list.push(f);
    }
    let have: BTreeSet<&str> = list.iter().map(|f| f.path.as_str()).collect();
    let gone: Vec<&String> = known.keys().filter(|p| !have.contains(p.as_str()) && !skipped(p)).collect();
    let say = |what: &str, v: &[String]| {
        if !v.is_empty() {
            println!("{what}:\n  {}", v.join("\n  "));
        }
    };
    say("no sources.toml covers", &bare);
    say("listed in a sources.toml but not in the bundle", &gone.into_iter().cloned().collect::<Vec<_>>());
    say("not named in the game's code (leave out if unused)", &unnamed);
    // What has not changed stays in its archive.
    let old = manifest().unwrap_or_default();
    for f in &mut list {
        f.pack = old.file.iter().find(|o| o.path == f.path && o.sha256 == f.sha256).map_or(0, |o| o.pack);
    }
    save(&old.bundle, &list)?;
    let new = list.iter().filter(|f| f.pack == 0).count();
    let total: u64 = list.iter().map(|f| f.bytes).sum();
    println!(
        "assets.toml: {} files, {:.1} MB, {new} not in an archive yet. Now run `cargo xtask bundle`.",
        list.len(),
        total as f64 / 1e6
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside() {
        assert!(safe("sky/day.jpg"));
        for p in ["", "/etc/x", "../x", "a/../../x", "a\\b", "C:/x", ".git/x"] {
            assert!(!safe(p), "{p}");
        }
    }

    #[test]
    fn archive_is_checked() {
        let file = |t: &str| File { path: "a/b.txt".into(), sha256: sha256(t.as_bytes()), bytes: 2, ..Default::default() };
        let mut tar = tar::Builder::new(GzBuilder::new().write(Vec::new(), Compression::fast()));
        let mut h = tar::Header::new_ustar();
        h.set_size(2);
        h.set_cksum();
        tar.append_data(&mut h, "a/b.txt", &b"hi"[..]).unwrap();
        let bytes = tar.into_inner().unwrap().finish().unwrap();
        let b = Bundle { sha256: sha256(&bytes), ..Default::default() };
        let to = std::env::temp_dir().join(format!("fairwhirl-xtask-{}", std::process::id()));
        assert!(unpack(&bytes, &b, &[file("hi")], &to).is_ok());
        assert_eq!(fs::read(to.join("a/b.txt")).unwrap(), b"hi");
        assert!(unpack(&bytes, &b, &[file("no")], &to).is_err());
        assert!(unpack(&bytes, &b, &[], &to).is_ok());
        assert!(unpack(&bytes, &Bundle::default(), &[file("hi")], &to).is_err());
        fs::remove_dir_all(to).unwrap();
    }

    #[test]
    fn finds_names_in_code() {
        let code = r#"["fairway"] "sky/{n}.jpg" load("ground/noise.png") "people/fan_""#;
        assert!(named(code, "ground/fairway_c.jpg") && named(code, "ground/noise.png") && named(code, "people/fan_07.glb"));
        assert!(!named(code, "ground/pebbles_c.jpg"));
    }
}
