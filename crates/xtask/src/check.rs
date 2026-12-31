// SPDX-License-Identifier: Apache-2.0
use crate::Result;
use std::{fs, process::Command};

const BANNED: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "icns", "tga", "psd", "hdr", "exr", "ktx", "ktx2", "dds", "ttf",
    "otf", "woff", "woff2", "wav", "ogg", "oga", "mp3", "flac", "opus", "m4a", "mp4", "webm", "mov", "avi", "glb", "gltf", "fbx",
    "obj", "blend", "usdz", "zip", "gz", "xz", "zst", "7z", "tar", "jar", "apk", "aab", "ipa", "exe", "dll", "so", "dylib", "a",
    "o", "rlib", "keystore", "p12", "bin", "pdf",
];

fn tracked() -> Result<Vec<String>> {
    let out = Command::new("git").args(["-c", "safe.directory=*", "ls-files", "-z"]).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(out.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect())
}

/// Why a file may not be in git, if it may not.
fn problem(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let ext = name.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    if ext.is_some_and(|e| BANNED.contains(&e.as_str())) {
        return Some("file type not allowed");
    }
    if bytes.contains(&0) || std::str::from_utf8(bytes).is_err() {
        return Some("binary content");
    }
    None
}

pub fn run() -> Result {
    let mut bad = Vec::new();
    for name in tracked()? {
        let Ok(bytes) = fs::read(&name) else { continue };
        if let Some(why) = problem(&name, &bytes) {
            bad.push(format!("{name}: {why}"));
        }
        let text = String::from_utf8_lossy(&bytes);
        let source = name.ends_with("Cargo.toml") || name.ends_with(".rs") || name.ends_with(".wgsl") || name.ends_with(".py");
        let licence = if name.starts_with("vendor/bevy_") {
            "SPDX-License-Identifier: MIT OR Apache-2.0"
        } else {
            "SPDX-License-Identifier: Apache-2.0"
        };
        if source && !text.lines().take(3).any(|l| l.contains(licence)) {
            bad.push(format!("{name}: no SPDX line"));
        }
    }
    if !crate::assets::downloads()? {
        bad.push("assets.toml: no archive to download, run `cargo xtask bundle`, upload it, then commit".into());
    }
    // Whoever has fetched a course keeps it for years.
    let names = crate::assets::names()?;
    let leans = fs::read_to_string(crate::folder::LEANS).unwrap_or_default();
    for l in leans.lines().filter(|l| !l.starts_with('#') && !names.iter().any(|n| n == l)) {
        bad.push(format!("{l}: courses that players have fetched need it, see {}", crate::folder::LEANS));
    }
    if bad.is_empty() {
        println!("repository check: ok");
        return Ok(());
    }
    Err(bad.join("\n").into())
}

#[cfg(test)]
mod tests {
    use super::problem;

    #[test]
    fn spots_what_must_stay_out() {
        assert!(problem("a/b.PNG", b"x").is_some());
        assert!(problem("logo.svg", b"<svg/>").is_some());
        assert!(problem("plain", &[1, 0, 2]).is_some());
        assert!(problem("src/main.rs", b"fn main() {}").is_none());
        assert!(problem(".gitignore", b"/target").is_none());
    }
}
