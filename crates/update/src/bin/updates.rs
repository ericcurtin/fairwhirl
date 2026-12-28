// SPDX-License-Identifier: Apache-2.0
//! `updates VERSION LAST OUT NAME=PATH ...` writes what the update of a release needs to OUT.
//! LAST has `update.txt` and the lists of the last release, or nothing. PATH is a package of one
//! file, or a folder as it is installed. `FAIRWHIRL_UPDATE_KEY` is the secret key as a PEM text.
//!
//! `updates courses LIST.json OUT` signs the list of courses that `cargo xtask course list` writes.

use fairwhirl_update::{Block, Control, PIECES, RELEASES, Want, Web, courses::Offers, keep, known, make};
use std::{env, error::Error, fs, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [first, last, out, packages @ ..] = &args[..] else { return Err("updates VERSION LAST OUT NAME=PATH ...".into()) };
    let key = make::Key::read(&env::var("FAIRWHIRL_UPDATE_KEY").map_err(|_| "FAIRWHIRL_UPDATE_KEY is missing")?)?;
    if !known().contains(&&*key.public()) {
        return Err("the game does not know this key, see crates/update/src/keys.rs".into());
    }
    if first == "courses" {
        let signed = key.sign(&fs::read(last)?);
        println!("{} courses", Offers::read(&signed, &known())?.courses.len());
        return Ok(fs::write(out, signed)?);
    }
    let last = make::last(Path::new(last), &known())?;
    let packages = packages
        .iter()
        .map(|p| p.split_once('=').ok_or(format!("{p}: NAME=PATH")).map(|(n, p)| make::Package::read(n, Path::new(p))))
        .collect::<Result<Result<Vec<_>, _>, _>>()??;
    // Programs of the last release, to say what has changed in them.
    let web = Web::usual()?;
    let old = env::temp_dir().join(format!("updates-{}", std::process::id()));
    let get = |b: &Block| {
        let (url, to) = (format!("{RELEASES}/download/v{}/{PIECES}", b.release), old.join(b.sha256.to_string()));
        keep(&web, &Want { url: &url, at: b.at, bytes: b.bytes, sha256: b.sha256 }, &to, &Control::default())?;
        Ok(fs::read(to)?)
    };
    for line in make::make(first.parse()?, &last, &packages, &key, Path::new(out), &get)? {
        println!("{line}");
    }
    fs::remove_dir_all(old).ok();
    Ok(())
}
