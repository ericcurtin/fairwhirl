// SPDX-License-Identifier: Apache-2.0
//! Finds the asset bundle.

use crate::handheld;
use std::path::PathBuf;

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

/// Files of one kind in a folder of the bundle, as asset paths.
pub fn list(dir: &str, ext: &str) -> Vec<String> {
    if let Ok(read) = std::fs::read_dir(PathBuf::from(folder()).join(dir)) {
        let mut v: Vec<String> =
            read.flatten().map(|e| format!("{dir}/{}", e.file_name().to_string_lossy())).filter(|f| f.ends_with(ext)).collect();
        v.sort();
        return v;
    }
    // Packed inside an app. The list has what was made while packing too.
    static FILES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let files = FILES.get_or_init(|| {
        let list = read("files.txt").and_then(|f| String::from_utf8(f).ok());
        list.map_or_else(|| manifest().map(String::from).collect(), |l| l.lines().map(String::from).collect())
    });
    let mut v: Vec<String> =
        files.iter().filter(|p| p.strip_prefix(dir).is_some_and(|r| r.starts_with('/')) && p.ends_with(ext)).cloned().collect();
    v.sort();
    v
}

/// The files that the bundle for phones is made from.
fn manifest() -> impl Iterator<Item = &'static str> {
    include_str!("../../../assets.toml").lines().filter_map(|l| l.strip_prefix("path = \"")?.strip_suffix('"'))
}

/// Whether a file is not only made while packing for phones.
pub fn shipped(file: &str) -> bool {
    manifest().any(|f| f == file)
}
