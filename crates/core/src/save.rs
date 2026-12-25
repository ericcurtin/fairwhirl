// SPDX-License-Identifier: Apache-2.0
//! Safe files: written to a temporary, flushed, then renamed over the old one.
//! The previous good file stays beside it as `.bak`.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const VERSION: u32 = 1;

#[derive(Debug)]
pub enum Loaded<T> {
    /// No file yet.
    New,
    Good(T),
    /// The main file was damaged and the backup was used.
    Restored(T),
    /// Neither file could be read. The damaged file was kept as `.damaged`.
    Damaged,
    /// Written by a newer version of the game.
    Newer(u32),
}

fn sibling(path: &Path, ext: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(ext);
    s.into()
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn store<T: Serialize>(path: &Path, data: &T) -> io::Result<()> {
    let body = serde_json::to_string(data)?;
    let text = format!("fairwhirl {VERSION} {:016x}\n{body}\n", hash(body.as_bytes()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = sibling(path, ".tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    if matches!(read::<serde_json::Value>(path), Ok(Some(_))) {
        // Copied, not moved, so there is always a file at `path`.
        fs::copy(path, sibling(path, ".bak"))?;
    }
    fs::rename(&tmp, path)?;
    #[cfg(unix)]
    if let Some(dir) = path.parent()
        && let Ok(d) = fs::File::open(dir)
    {
        d.sync_all().ok();
    }
    Ok(())
}

enum Bad {
    Newer(u32),
    Broken,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Bad> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Bad::Broken),
    };
    let (head, body) = text.split_once('\n').ok_or(Bad::Broken)?;
    let body = body.trim_end();
    let mut parts = head.split(' ');
    if parts.next() != Some("fairwhirl") {
        return Err(Bad::Broken);
    }
    let version: u32 = parts.next().and_then(|v| v.parse().ok()).ok_or(Bad::Broken)?;
    if version > VERSION {
        return Err(Bad::Newer(version));
    }
    let sum = parts.next().and_then(|v| u64::from_str_radix(v, 16).ok()).ok_or(Bad::Broken)?;
    if sum != hash(body.as_bytes()) {
        return Err(Bad::Broken);
    }
    serde_json::from_str(body).map(Some).map_err(|_| Bad::Broken)
}

pub fn load<T: DeserializeOwned>(path: &Path) -> Loaded<T> {
    let main = read(path);
    match main {
        Ok(Some(v)) => return Loaded::Good(v),
        Err(Bad::Newer(v)) => return Loaded::Newer(v),
        _ => {}
    }
    match (main, read(&sibling(path, ".bak"))) {
        (_, Ok(Some(v))) => Loaded::Restored(v),
        (Ok(None), _) => Loaded::New,
        _ => {
            fs::copy(path, sibling(path, ".damaged")).ok();
            Loaded::Damaged
        }
    }
}

/// Reads one file and touches nothing else, for files that come from elsewhere.
pub fn read_only<T: DeserializeOwned>(path: &Path) -> Loaded<T> {
    match read(path) {
        Ok(Some(v)) => Loaded::Good(v),
        Ok(None) => Loaded::New,
        Err(Bad::Newer(v)) => Loaded::Newer(v),
        Err(Bad::Broken) => Loaded::Damaged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Progress;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fairwhirl-{name}-{}", std::process::id()));
        fs::remove_dir_all(&d).ok();
        d.join("save.fw")
    }

    #[test]
    fn round_trip_with_real_progress() {
        let p = dir("trip");
        assert!(matches!(load::<Progress>(&p), Loaded::New));
        let mut v = Progress::default();
        v.xp = 42;
        v.challenges_done.insert((3, 1));
        v.trends.insert(crate::Club::Driver, vec![]);
        store(&p, &v).unwrap();
        match load::<Progress>(&p) {
            Loaded::Good(g) => assert_eq!(g, v),
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn damage_falls_back_to_the_backup() {
        let p = dir("damage");
        store(&p, &1u32).unwrap();
        store(&p, &2u32).unwrap();
        let mut t = fs::read_to_string(&p).unwrap();
        t.truncate(t.len() / 2);
        fs::write(&p, t).unwrap();
        assert!(matches!(load::<u32>(&p), Loaded::Restored(1)));
        // Saving again must not replace the good backup with the damaged file.
        store(&p, &3u32).unwrap();
        fs::write(&p, "junk").unwrap();
        assert!(matches!(load::<u32>(&p), Loaded::Restored(1)));
        fs::write(sibling(&p, ".bak"), "junk").unwrap();
        assert!(matches!(load::<u32>(&p), Loaded::Damaged));
        assert!(sibling(&p, ".damaged").exists());
    }

    #[test]
    fn a_crash_before_the_rename_loses_nothing() {
        let p = dir("crash");
        store(&p, &7u32).unwrap();
        fs::write(sibling(&p, ".tmp"), "half a fi").unwrap();
        assert!(matches!(load::<u32>(&p), Loaded::Good(7)));
        fs::write(&p, "fairwhirl 99 0\n{}\n").unwrap();
        assert!(matches!(load::<u32>(&p), Loaded::Newer(99)));
    }
}
