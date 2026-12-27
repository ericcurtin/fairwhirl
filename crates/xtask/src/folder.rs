// SPDX-License-Identifier: Apache-2.0
//! Course folders: guess what is left out, check, pack.

use crate::Result;
use fairwhirl_course::{Folder, check, guess, pack};
use std::{fs, path::Path};

/// Adds to `holes.toml` what is not there yet.
pub fn make(dir: &str) -> Result {
    let dir = Path::new(dir);
    let mut f = Folder::read(dir)?;
    for line in guess::fill(&mut f) {
        println!("{line}");
    }
    f.write_holes(dir)?;
    println!("holes.toml is written. Correct what is wrong; to have something guessed again, take its line out.\n");
    tell(&f)
}

pub fn check(dir: &str) -> Result {
    tell(&Folder::read(Path::new(dir))?)
}

pub fn pack(dir: &str, out: &str) -> Result {
    let f = Folder::read(Path::new(dir))?;
    tell(&f)?;
    let bytes = pack::pack(&f)?;
    println!("{out}: {:.2} MB", bytes.len() as f64 / 1e6);
    Ok(fs::write(out, bytes)?)
}

fn tell(f: &Folder) -> Result {
    let r = check::check(f);
    println!("{}, version {}\n{}", f.about.name, f.about.version, r.card.join("\n"));
    r.notes.iter().for_each(|n| println!("look: {n}"));
    if r.faults.is_empty() {
        println!("no faults");
        return Ok(());
    }
    Err(format!("{} to repair\n{}", r.faults.len(), r.faults.join("\n")).into())
}
