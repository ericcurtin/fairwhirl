// SPDX-License-Identifier: Apache-2.0
use crate::Result;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use zip::{CompressionMethod, write::SimpleFileOptions};

/// The top of the repository.
pub fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).unwrap_or(here).to_path_buf()
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Every file below a folder, as sorted paths with `/`.
pub fn files(dir: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, base: &str, out: &mut Vec<String>) -> Result {
        for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let e = e?;
            let name = format!("{base}{}", e.file_name().to_string_lossy());
            if e.path().is_dir() { walk(&e.path(), &format!("{name}/"), out)? } else { out.push(name) }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Writes a file and the folders above it.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Runs a program and fails if it fails.
pub fn run(cmd: &mut Command) -> Result {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    // Never print passwords.
    println!("> {name} {}", args.iter().map(|a| if a.starts_with("pass:") { "***" } else { a }).collect::<Vec<_>>().join(" "));
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{name}: {s}").into()),
        Err(e) => Err(format!("cannot run {name}: {e}").into()),
    }
}

/// The version of this build. A published build gets its own from `FAIRWHIRL_VERSION`, and so does the game.
pub fn version() -> String {
    std::env::var("FAIRWHIRL_VERSION").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").into())
}

pub fn cargo() -> Command {
    let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    c.current_dir(root());
    c
}

pub fn metadata(extra: &[&str]) -> Result<serde_json::Value> {
    let out = cargo().args(["metadata", "--format-version", "1", "--locked"]).args(extra).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// The game, built from this source.
pub fn game() -> Result<PathBuf> {
    run(cargo().args(["build", "--release", "--quiet", "-p", "fairwhirl"]))?;
    Ok(target_dir()?.join("release").join(format!("fairwhirl{}", std::env::consts::EXE_SUFFIX)))
}

/// Where cargo puts what it builds.
pub fn target_dir() -> Result<PathBuf> {
    let m = metadata(&["--no-deps"])?;
    Ok(m["target_directory"].as_str().ok_or("cargo metadata has no target_directory")?.into())
}

/// The value after an option such as `--out`.
pub fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// How a file goes into a zip. Pictures and sounds are packed already, but not those for the graphics
/// chips of phones, whatever they are called.
pub fn zipped(name: &str, bytes: &[u8]) -> SimpleFileOptions {
    let done = [".jpg", ".png", ".ogg", ".otf", ".fwcourse"].iter().any(|e| name.ends_with(e)) && !bytes.starts_with(b"FWTX");
    let o = SimpleFileOptions::default();
    if done {
        o.compression_method(CompressionMethod::Stored)
    } else {
        o.compression_method(CompressionMethod::Deflated).compression_level(Some(9))
    }
}

/// Whether phones are held upright in the game that is packed: the feature `upright` of the game, as it is set there or,
/// to try it, with FAIRWHIRL_UPRIGHT.
pub fn upright() -> bool {
    let own = std::fs::read_to_string(root().join("crates/game/Cargo.toml")).unwrap_or_default();
    let usual = own.split("\ndefault = [").nth(1).and_then(|s| s.split(']').next()).is_some_and(|s| s.contains("\"upright\""));
    usual || std::env::var_os("FAIRWHIRL_UPRIGHT").is_some_and(|v| !v.is_empty())
}
