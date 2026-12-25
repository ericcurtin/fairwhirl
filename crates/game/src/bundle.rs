// SPDX-License-Identifier: Apache-2.0
//! Finds the asset bundle.

use crate::handheld;
use std::path::PathBuf;

/// Written last, when the bundle for phones is complete.
const MARK: &str = "phone.txt";

pub fn folder() -> String {
    crate::platform::here().assets()
}

/// `FAIRWHIRL_ASSETS`, then `assets` beside the program, then `assets` here.
pub fn usual() -> String {
    if cfg!(any(target_os = "android")) {
        return "assets".into();
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("assets")));
    let mac = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("../Resources/assets")));
    let named = std::env::var_os("FAIRWHIRL_ASSETS").map(PathBuf::from);
    let there = |p: &PathBuf| p.join("sky/sky.json").exists();
    [named, beside, mac, Some(PathBuf::from("assets"))]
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

/// Files of one kind in a folder of the bundle, as asset paths.
pub fn list(dir: &str, ext: &str) -> Vec<String> {
    if let Ok(read) = std::fs::read_dir(PathBuf::from(folder()).join(dir)) {
        let mut v: Vec<String> =
            read.flatten().map(|e| format!("{dir}/{}", e.file_name().to_string_lossy())).filter(|f| f.ends_with(ext)).collect();
        v.sort();
        return v;
    }
    // Packed inside an app: the manifest knows what is there.
    include_str!("../../../assets.toml")
        .lines()
        .filter_map(|l| l.strip_prefix("path = \"")?.strip_suffix('"'))
        .filter(|p| p.strip_prefix(dir).is_some_and(|r| r.starts_with('/')) && p.ends_with(ext))
        .map(String::from)
        .collect()
}
