// SPDX-License-Identifier: Apache-2.0
//! Course folders: guess what is left out, check, pack.

use crate::{Result, drawn, ink::PLANS};
use fairwhirl_content::{
    HoleMap, course,
    course::{Source, courses},
};
use fairwhirl_course::{Folder, check, guess, pack};
use std::{fs, path::Path, time::Instant};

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
    let plans = drawn::plans(&course::open(&bytes)?)?;
    let bytes = pack::with(bytes, PLANS, &plans)?;
    println!("{out}: {:.2} MB", bytes.len() as f64 / 1e6);
    Ok(fs::write(out, bytes)?)
}

/// How long a packed course takes to open, and each hole of it, beside the courses in the program.
pub fn time(file: &str) -> Result {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let packed = course::on_shelf(Source::File(Path::new(file).into()))?;
    println!("{}: on the shelf after {:.0} ms", packed.name, ms(t));
    let t = Instant::now();
    packed.pack.as_ref().map(|p| p.land()).transpose()?;
    println!("its land is open after {:.0} ms", ms(t));
    for c in [&packed, &courses()[0]] {
        let all: Vec<f64> = (0..c.holes.len())
            .map(|i| {
                let t = Instant::now();
                HoleMap::of(c, i, 0);
                ms(t)
            })
            .collect();
        let each: Vec<String> = all.iter().map(|v| format!("{v:.0}")).collect();
        println!("{}: a hole {:.0} ms, each {}", c.name, all.iter().sum::<f64>() / all.len() as f64, each.join(" "));
    }
    Ok(())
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
