// SPDX-License-Identifier: Apache-2.0
//! Finds the asset bundle.

use std::path::PathBuf;

/// `FAIRWHIRL_ASSETS`, then `assets` beside the program, then `assets` here.
pub fn folder() -> String {
    if cfg!(any(target_os = "android")) {
        return "assets".into();
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("assets")));
    let mac = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("../Resources/assets")));
    let named = std::env::var_os("FAIRWHIRL_ASSETS").map(PathBuf::from);
    [named, beside, mac, Some(PathBuf::from("assets"))]
        .into_iter()
        .flatten()
        .find(|p| p.join("sky/sky.json").exists())
        .and_then(|p| p.canonicalize().ok())
        .map_or_else(|| "assets".into(), |p| p.to_string_lossy().into_owned())
}

/// Whether this is the bundle for phones, with small pictures made by `cargo xtask phone`.
pub fn phone() -> bool {
    static MARK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(target_os = "android") || *MARK.get_or_init(|| PathBuf::from(folder()).join("phone.txt").exists())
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
