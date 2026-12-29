// SPDX-License-Identifier: Apache-2.0
//! Finds the asset bundle, and what the open course brings along beside it.

use crate::handheld;
use bevy::asset::io::{
    AssetReader, AssetReaderError, AssetSource, AssetSourceBuilder, ErasedAssetReader, PathStream, Reader, VecReader,
};
use fairwhirl_content::pack::{Packed, Source};
use std::{
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
};

/// The course that is played. Its models and pictures are found before those of the bundle.
static OPEN: RwLock<Option<Packed>> = RwLock::new(None);

fn open() -> std::sync::RwLockReadGuard<'static, Option<Packed>> {
    OPEN.read().unwrap_or_else(PoisonError::into_inner)
}

/// From now on this course is played.
pub fn turn_to(course: Option<Packed>) {
    *OPEN.write().unwrap_or_else(PoisonError::into_inner) = course;
}

/// Why a course cannot be shown here although it can be read.
pub fn unfit(c: &Packed) -> Option<String> {
    if c.files().next().is_some() && c.phone != phone() {
        return Some("This course is for another kind of device. Delete it and get it again.".into());
    }
    let lost = c.leans.iter().find(|f| !there(f))?;
    bevy::log::error!("{lost} is not in this version of the game");
    Some("This course needs another version of the game.".into())
}

/// Reads for the engine.
struct Shelf(Box<dyn ErasedAssetReader>);

impl AssetReader for Shelf {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        // A copy, so that nobody who opens another course has to wait while this is unpacked.
        let course = open().clone();
        let name = path.to_str().unwrap_or_default().replace('\\', "/");
        let brought: Box<dyn Reader + 'a> = match course.and_then(|c| c.bring(&name)) {
            Some(Ok(b)) => Box::new(VecReader::new(b)),
            Some(Err(e)) => return Err(std::io::Error::other(format!("{name}: {e}")).into()),
            None => self.0.read(path).await?,
        };
        Ok(brought)
    }
    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.0.read_meta(path).await
    }
    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        self.0.read_directory(path).await
    }
    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.0.is_directory(path).await
    }
}

/// Where the engine finds models and pictures.
pub fn source() -> AssetSourceBuilder {
    let mut own = AssetSource::get_default_reader(folder());
    AssetSourceBuilder::platform_default(&folder(), None).with_reader(move || Box::new(Shelf(own())))
}

/// Written last, when the bundle for phones is complete.
const MARK: &str = "phone.txt";

pub fn folder() -> String {
    crate::platform::here().assets()
}

/// `FAIRWHIRL_ASSETS`, then `assets` beside the program or where an update has put them, then
/// `assets` here.
pub fn usual() -> String {
    if cfg!(any(target_os = "android")) {
        return "assets".into();
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("assets")));
    let mac = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("../Resources/assets")));
    let newer = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(format!("v{}/assets", crate::VERSION))));
    let named = std::env::var_os("FAIRWHIRL_ASSETS").map(PathBuf::from);
    let there = |p: &PathBuf| p.join("sky/sky.json").exists();
    [named, newer, beside, mac, Some(PathBuf::from("assets"))]
        .into_iter()
        .flatten()
        .find(there)
        .and_then(|p| p.canonicalize().ok())
        .map(|p| if handheld::on() { Some(small(&p)).filter(|s| s.join(MARK).exists()).unwrap_or(p) } else { p })
        .map_or_else(|| "assets".into(), |p| p.to_string_lossy().into_owned())
}

/// The bundle with small pictures lies beside the usual one, as `assets-small`.
fn small(all: &std::path::Path) -> PathBuf {
    let name = all.file_name().unwrap_or_default().to_string_lossy();
    all.with_file_name(format!("{name}-small"))
}

/// Whether this is the bundle for phones, with small pictures made by `cargo xtask phone`.
pub fn phone() -> bool {
    static KNOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(target_os = "android") || *KNOWN.get_or_init(|| PathBuf::from(folder()).join(MARK).exists())
}

/// Whether to save memory and work wherever it can be done.
pub fn lean() -> bool {
    phone() || handheld::on()
}

/// A file that is needed before the engine runs.
pub fn read(name: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "android")]
    {
        use std::io::Read;
        let mut all = Vec::new();
        let name = std::ffi::CString::new(name).ok()?;
        bevy::android::ANDROID_APP.get()?.asset_manager().open(&name)?.read_to_end(&mut all).ok()?;
        Some(all)
    }
    #[cfg(not(target_os = "android"))]
    std::fs::read(PathBuf::from(folder()).join(name)).ok()
}

/// A packed course in the bundle. It stays where it is: inside an app too only what is needed is read.
pub fn course(name: &str) -> Option<Source> {
    #[cfg(target_os = "android")]
    {
        use std::io::{Read, Seek, SeekFrom};
        let name = std::ffi::CString::new(name).ok()?;
        let open = move || bevy::android::ANDROID_APP.get()?.asset_manager().open(&name);
        let len = open()?.length();
        let read = move |from: usize, n: usize| {
            let (mut file, mut out) = (open()?, vec![0; n]);
            file.seek(SeekFrom::Start(from as u64)).ok()?;
            file.read_exact(&mut out).ok()?;
            Some(out)
        };
        Some(Source::Ask(len, std::sync::Arc::new(read)))
    }
    #[cfg(not(target_os = "android"))]
    Some(Source::File(PathBuf::from(folder()).join(name).into()))
}

/// Whether the bundle has a file.
fn there(name: &str) -> bool {
    PathBuf::from(folder()).join(name).exists() || files().is_some_and(|f| f.binary_search_by(|x| x.as_str().cmp(name)).is_ok())
}

/// Files of one kind in a folder, of the bundle and of the open course, as asset paths.
pub fn list(dir: &str, ext: &str) -> Vec<String> {
    let mut all = own(dir, ext);
    if let Some(c) = open().as_ref() {
        let here = |f: &&str| {
            f.ends_with(ext) && f.strip_prefix(dir).and_then(|r| r.strip_prefix('/')).is_some_and(|r| !r.contains('/'))
        };
        all.extend(c.files().filter(here).map(String::from));
        all.sort();
        all.dedup();
    }
    all
}

/// All files, when the bundle is packed inside an app. The list has what was made while packing too.
fn files() -> Option<&'static Vec<String>> {
    static FILES: std::sync::OnceLock<Option<Vec<String>>> = std::sync::OnceLock::new();
    let read = || {
        if Path::new(&folder()).is_dir() {
            return None;
        }
        let list = read("files.txt").and_then(|f| String::from_utf8(f).ok());
        let mut all =
            list.map_or_else(|| manifest().map(String::from).collect(), |l| l.lines().map(String::from).collect::<Vec<_>>());
        all.sort();
        Some(all)
    };
    FILES.get_or_init(read).as_ref()
}

fn own(dir: &str, ext: &str) -> Vec<String> {
    if let Ok(read) = std::fs::read_dir(PathBuf::from(folder()).join(dir)) {
        let mut v: Vec<String> =
            read.flatten().map(|e| format!("{dir}/{}", e.file_name().to_string_lossy())).filter(|f| f.ends_with(ext)).collect();
        v.sort();
        return v;
    }
    let files = files().into_iter().flatten();
    files.filter(|p| p.strip_prefix(dir).is_some_and(|r| r.starts_with('/')) && p.ends_with(ext)).cloned().collect()
}

/// The files that the bundle for phones is made from.
fn manifest() -> impl Iterator<Item = &'static str> {
    include_str!("../../../assets.toml").lines().filter_map(|l| l.strip_prefix("path = \"")?.strip_suffix('"'))
}

/// Whether a file is not only made while packing for phones.
pub fn shipped(file: &str) -> bool {
    manifest().any(|f| f == file) || open().as_ref().is_some_and(|c| c.has(file) && !c.made.iter().any(|m| m == file))
}
