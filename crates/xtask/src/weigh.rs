// SPDX-License-Identifier: Apache-2.0
//! What a packed course costs a phone: the game itself draws the view from every tee in the lowest
//! quality and counts. A course that is too heavy is not given out.

use crate::{Result, util};
use fairwhirl_content::course::{self, Source};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// The most that the view from a tee may cost: what the heaviest one of Porto Velara does.
const CORNERS: u32 = 275;
const DRAWS: u32 = 172;

/// Draws and thousand corners in a line that the game writes for `sum NAME`.
fn counts(log: &str, name: &str) -> Option<(u32, u32)> {
    let line = log.lines().find_map(|l| l.split_once(&format!("sum {name}: ")))?.1;
    let of = |what: &str| line.split_once(what)?.0.rsplit([' ', ',']).next()?.parse().ok();
    Some((of(" draws")?, of(" thousand corners")?))
}

/// The bundle for phones, if there is one: `FAIRWHIRL_PHONE`, or `assets-small` as `cargo xtask phone` is told in the guide.
pub fn bundle() -> Option<PathBuf> {
    let dir = std::env::var_os("FAIRWHIRL_PHONE").map_or_else(|| util::root().join("assets-small"), PathBuf::from);
    dir.is_dir().then_some(dir)
}

/// Prints what each tee costs and returns those that cost too much.
pub fn weigh(file: &Path, phone: &Path) -> Result<Vec<String>> {
    let c = course::on_shelf(Source::File(file.into()))?;
    let work = std::env::temp_dir().join(format!("fairwhirl-weigh-{}", std::process::id()));
    fs::create_dir_all(work.join("courses"))?;
    fs::copy(file, work.join("courses").join(format!("{}.fwcourse", c.id)))?;
    let tees = 1..=c.holes.len();
    let one =
        |n: usize| format!("play course={} hole={n} golfer=juno seed=5; until aim; wait 6; sum -; wait 1; sum tee{n}; ", c.id);
    let script = tees.clone().map(one).collect::<String>() + "quit";
    util::run(util::cargo().args(["build", "--release", "--quiet", "-p", "fairwhirl"]))?;
    let game = util::target_dir()?.join("release").join(format!("fairwhirl{}", std::env::consts::EXE_SUFFIX));
    let how = "--headless --quality lowest --split --pace --size 2460x1080 --scale 2.6 --fps 30";
    println!("{} is drawn as on a phone, from {} tees", c.name, c.holes.len());
    let done = Command::new(game)
        .args(how.split(' '))
        .args(["--script", &script, "--out"])
        .arg(&work)
        .env("FAIRWHIRL_COURSES", work.join("courses"))
        .env("FAIRWHIRL_DATA", work.join("data"))
        .env("FAIRWHIRL_ASSETS", phone.canonicalize()?)
        .output()?;
    fs::remove_dir_all(&work).ok();
    let log = String::from_utf8_lossy(&[done.stdout, done.stderr].concat()).into_owned();
    if !done.status.success() {
        return Err(format!("the game ended with {}:\n{}", done.status, last(&log)).into());
    }
    let mut bad = vec![];
    for n in tees {
        let Some((draws, corners)) = counts(&log, &format!("tee{n}")) else {
            return Err(format!("the tee of {n} was not drawn:\n{}", last(&log)).into());
        };
        println!("{n:2}  {draws:4} draws  {corners:5} thousand corners");
        if draws > DRAWS || corners > CORNERS {
            bad.push(format!(
                "hole {n} is too heavy for a phone: {draws} draws of {DRAWS}, {corners} thousand corners of {CORNERS}"
            ));
        }
    }
    Ok(bad)
}

fn last(log: &str) -> String {
    let all: Vec<_> = log.lines().collect();
    all[all.len().saturating_sub(12)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_read() {
        let log = "x INFO sum -: 1 pictures; 5 draws, 1 thousand triangles, 7 thousand corners\n\
                   x INFO sum tee1: 1 pictures; 170 draws, 169 thousand triangles, 187 thousand corners, 4.8 million\n\
                   x INFO sum tee11: 1 pictures; 9 draws, 9 thousand triangles, 9 thousand corners";
        assert_eq!(counts(log, "tee1"), Some((170, 187)));
        assert_eq!(counts(log, "tee11"), Some((9, 9)));
        assert_eq!(counts(log, "tee2"), None);
    }
}
