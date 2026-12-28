// SPDX-License-Identifier: Apache-2.0
//! Development tasks. Run `cargo xtask` for the list.

mod android;
mod assets;
mod capture;
mod check;
mod compare;
mod country;
mod drawn;
mod far;
mod fewer;
mod folder;
mod icon;
#[path = "../../game/src/ui/ink.rs"]
#[expect(dead_code, reason = "the game draws the rest while it runs")]
mod ink;
mod join;
mod map;
mod notices;
mod package;
mod phone;
mod property;
mod seen;
mod shaders;
#[path = "../../game/src/short.rs"]
mod short;
mod solids;
#[path = "../../game/src/splash.rs"]
#[expect(dead_code, reason = "only the look counts here")]
mod splash;
mod strong;
mod util;
mod weigh;
mod whole;

use std::{path::Path, process::ExitCode};

/// The app's name for the systems that want one.
const ID: &str = "io.github.ericcurtin.fairwhirl";

const HELP: &str = "cargo xtask <task>

  check    Fail if git tracks a binary, image, font, audio, model or archive,
           or a crate has no licence line
  map [dir] [hole]
           Draw a plan of each hole as a PPM picture
  course FILE.ron [dir]
           Check one course file and draw its plans
  course make FOLDER
           Fill in the tees, pins and card of a course folder from its drawing and heights
  course check FOLDER
           Say what is wrong with a course folder, and what each tee costs a phone
  course whole FILE.fwcourse OUT
           Make the files that players get, for computers and for phones
  course pack FOLDER OUT.fwcourse
           Make the file that players get
  course list OUT FILE.fwcourse ...
           Make the list of the courses that players can fetch
  course time FILE.fwcourse
           Tell how long it takes to open, and each hole
  course compare FILE.fwcourse [ROUNDS]
           Hold a packed course against the same course of the older kind
  course lay PLAN.toml FOLDER
           Put the holes of a course of the older kind on one property
  assets [--from FOLDER|ARCHIVE] [--check]
           Fetch the asset bundle into ./assets and check every file
  assets --write FOLDER
           Describe a bundle folder in assets.toml
  bundle FOLDER OUT
           Pack new and changed files into the next archive and note its sha256 in assets.toml
  phone FOLDER OUT
           Make the bundle for phones: smaller pictures, packed for their graphics chips
  shaders [--out BUNDLE] [LIST..]
           Finish the shaders in crates/game/shaders.txt for phones, to see that all of them
           still fit. Lists written by `fairwhirl --shaders FILE` replace it first
  solids FOLDER
           Work out what stops a ball from the models of a bundle folder
  package TARGET [--no-assets] [--profile dist] [--out DIR] [--assets DIR]
           Build the game and pack it for players
  capture DEMO OUT.mp4 [--size 1920x1200] [--fps 60] [--quality high] [--profile release]
           Film a demo script
  notices [--check]
           List linked crates in THIRD_PARTY.md
  icons [dir]
           Draw the app icon as PNG files, to look at
";

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = match args.first().map(String::as_str) {
        Some("check") => check::run(),
        Some("map") => map::run(args.get(1).map_or("out/maps", String::as_str), args.get(2).and_then(|n| n.parse().ok())),
        Some("course") => match args.get(1) {
            Some(f) if f == "pack" => match &args[2..] {
                [dir, out] => folder::pack(dir, out),
                _ => Err("usage: cargo xtask course pack FOLDER OUT".into()),
            },
            Some(f) if f == "whole" => match &args[2..] {
                [file, out] => folder::whole(file, out),
                _ => Err("usage: cargo xtask course whole FILE.fwcourse OUT".into()),
            },
            Some(f) if f == "list" => match &args[2..] {
                [out, files @ ..] if !files.is_empty() => folder::list(out, files),
                _ => Err("usage: cargo xtask course list OUT FILE.fwcourse ...".into()),
            },
            Some(f) if f == "time" => match args.get(2) {
                Some(f) => folder::time(f),
                None => Err("usage: cargo xtask course time FILE.fwcourse".into()),
            },
            Some(f) if f == "compare" => match args.get(2) {
                Some(f) => compare::run(f, args.get(3).and_then(|n| n.parse().ok()).unwrap_or(4)),
                None => Err("usage: cargo xtask course compare FILE.fwcourse [ROUNDS]".into()),
            },
            Some(f) if f == "lay" => match &args[2..] {
                [plan, out] => property::run(plan, out),
                _ => Err("usage: cargo xtask course lay PLAN.toml FOLDER".into()),
            },
            Some(f) if ["make", "check"].contains(&f.as_str()) => match (f.as_str(), args.get(2)) {
                ("make", Some(dir)) => folder::make(dir),
                (_, Some(dir)) => folder::check(dir),
                _ => Err(format!("usage: cargo xtask course {f} FOLDER").into()),
            },
            Some(f) => map::course(f, args.get(2).map_or("out/maps", String::as_str)),
            None => Err("usage: cargo xtask course FILE.ron [dir]".into()),
        },
        Some("assets") => assets::run(&args[1..]),
        Some("bundle") => match &args[1..] {
            [dir, out] => assets::bundle(Path::new(dir), Path::new(out)),
            _ => Err("usage: cargo xtask bundle FOLDER OUT".into()),
        },
        Some("phone") => match &args[1..] {
            [dir, out] => phone::run(Path::new(dir), Path::new(out)),
            _ => Err("usage: cargo xtask phone FOLDER OUT".into()),
        },
        Some("shaders") => shaders::run(&args[1..]),
        Some("solids") => match args.get(1) {
            Some(dir) => solids::run(Path::new(dir)),
            None => Err("usage: cargo xtask solids FOLDER".into()),
        },
        Some("package") => package::package(&args[1..]),
        Some("capture") => capture::run_demo(&args[1..]),
        Some("notices") => notices::run(args.iter().any(|a| a == "--check")),
        Some("icons") => icon::run(Path::new(args.get(1).map_or("out/icons", String::as_str))),
        None | Some("help" | "--help") => {
            print!("{HELP}\nPackage targets: {}\n", package::names());
            Ok(())
        }
        Some(t) => Err(format!("no task called {t}\n\n{HELP}").into()),
    };
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
