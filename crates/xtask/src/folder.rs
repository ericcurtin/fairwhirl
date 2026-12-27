// SPDX-License-Identifier: Apache-2.0
//! Course folders: guess what is left out, check.

use crate::Result;
use fairwhirl_course::{Folder, check, guess};
use std::path::Path;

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
