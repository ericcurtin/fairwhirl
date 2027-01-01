// SPDX-License-Identifier: Apache-2.0
//! Course folders: guess what is left out, check, pack.

use crate::{
    Result, drawn,
    ink::PLANS,
    util::{self, sha256},
    weigh, whole,
};
use fairwhirl_content::{
    Course, HoleMap, course,
    course::{Source, courses},
    pack::format_of,
};
use fairwhirl_course::{Folder, check, guess, pack};
use std::{collections::BTreeSet, fs, path::Path, time::Instant};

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

/// The list of the courses that players can fetch, in the top folder. A release signs it.
const LIST: &str = "courses.json";
/// What those courses take from the game.
pub const LEANS: &str = "crates/content/data/leans.txt";

pub fn check(dir: &str) -> Result {
    let f = Folder::read(Path::new(dir))?;
    tell(&f)?;
    let Some(phone) = weigh::bundle() else {
        println!("not weighed: that needs the bundle for phones, see FAIRWHIRL_PHONE");
        return Ok(());
    };
    let work = std::env::temp_dir().join(format!("fairwhirl-check-{}", std::process::id()));
    fs::create_dir_all(&work)?;
    let (land, small) = (work.join("land.fwcourse"), work.join("small.fwcourse"));
    fs::write(&land, pack::pack(&f)?)?;
    let bad = whole::make(&land, &phone).and_then(|w| Ok(fs::write(&small, &w[1])?)).and_then(|()| weigh::weigh(&small, &phone));
    fs::remove_dir_all(&work).ok();
    light(&bad?)
}

/// The files that players get, under the names they are fetched by.
fn wholes(file: &str, out: &Path, phone: &Path) -> Result<(Course, [Vec<u8>; 2])> {
    let c = course::on_shelf(Source::File(Path::new(file).into()))?;
    println!("{}, version {}", c.name, c.version);
    let both = whole::make(Path::new(file), phone)?;
    fs::create_dir_all(out)?;
    for (bytes, end) in both.iter().zip(["", "-phone"]) {
        fs::write(out.join(format!("{}-{}{end}.fwcourse", c.id, c.version)), bytes)?;
    }
    println!("  the files are {:.1} MB and {:.1} MB", both[0].len() as f64 / 1e6, both[1].len() as f64 / 1e6);
    Ok((c, both))
}

pub fn whole(file: &str, out: &str) -> Result {
    let phone = weigh::bundle().ok_or("that needs the bundle for phones, see FAIRWHIRL_PHONE")?;
    wholes(file, Path::new(out), &phone).map(|_| ())
}

/// Fails if a tee is too heavy for a phone.
fn light(bad: &[String]) -> Result {
    bad.iter().for_each(|b| println!("wrong: {b}"));
    if bad.is_empty() { Ok(()) } else { Err(format!("{} tees are too heavy for a phone", bad.len()).into()) }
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

/// Makes the files that players fetch, and the list of them. That still has to be signed, see
/// `crates/update/src/bin/updates.rs`. A course that is too heavy for a phone is not listed.
pub fn list(out: &str, files: &[String]) -> Result {
    let out = Path::new(out);
    let to = &util::root().join(LIST);
    let phone = weigh::bundle().ok_or("no course is offered unweighed: that needs the bundle for phones, see FAIRWHIRL_PHONE")?;
    // Players never go back to a lower number.
    let last = fs::read(to).ok().map(|b| serde_json::from_slice::<serde_json::Value>(&b)).transpose()?;
    let number = last.and_then(|l| l["number"].as_u64()).unwrap_or(0) + 1;
    let (mut all, mut leans) = (vec![], BTreeSet::new());
    for f in files {
        let (c, [computer, small]) = wholes(f, out, &phone)?;
        light(&weigh::weigh(&out.join(format!("{}-{}-phone.fwcourse", c.id, c.version)), &phone)?)?;
        let own = course::on_shelf(Source::Bytes(computer.as_slice().into()))?;
        leans.extend(own.pack.iter().flat_map(|p| p.leans.iter().cloned()));
        all.push(serde_json::json!({
            "id": c.id, "name": c.name, "place": c.place, "version": c.version, "format": format_of(c.holes.len()),
            "holes": c.holes.len(), "par": c.holes.iter().map(|h| h.par).sum::<u32>(),
            "long": (0..c.holes.len()).map(|i| c.lengths(i)[0]).sum::<f64>().round(),
            "bytes": computer.len(), "sha256": sha256(&computer),
            "phone": { "bytes": small.len(), "sha256": sha256(&small) },
        }));
    }
    let list = serde_json::json!({ "number": number, "courses": all });
    fs::write(to, serde_json::to_vec_pretty(&list)?)?;
    let head = "# Files of the game that courses which players have fetched rely on. They stay in the bundle. Written by `cargo xtask course list`.\n";
    let before = fs::read_to_string(util::root().join(LEANS)).unwrap_or_default();
    leans.extend(before.lines().filter(|l| !l.starts_with('#')).map(String::from));
    fs::write(util::root().join(LEANS), head.to_string() + &leans.into_iter().map(|l| l + "\n").collect::<String>())?;
    println!(
        "{LIST} is number {number}. First upload the files in {} to the release `courses`, then commit it with {LEANS}.",
        out.display()
    );
    Ok(())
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
