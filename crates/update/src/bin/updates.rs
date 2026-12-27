// SPDX-License-Identifier: Apache-2.0
//! `updates VERSION LAST OUT NAME=PATH ...` writes what the update of a release needs to OUT.
//! LAST has `update.txt` and the lists of the last release, or nothing. PATH is a package of one
//! file, or a folder as it is installed. `FAIRWHIRL_UPDATE_KEY` is the secret key as a PEM text.

use fairwhirl_update::{known, make};
use std::{env, error::Error, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [version, last, out, packages @ ..] = &args[..] else { return Err("updates VERSION LAST OUT NAME=PATH ...".into()) };
    let key = make::Key::read(&env::var("FAIRWHIRL_UPDATE_KEY").map_err(|_| "FAIRWHIRL_UPDATE_KEY is missing")?)?;
    if !known().contains(&&*key.public()) {
        return Err("the game does not know this key, see crates/update/src/keys.rs".into());
    }
    let last = make::last(Path::new(last), &known())?;
    let packages = packages
        .iter()
        .map(|p| p.split_once('=').ok_or(format!("{p}: NAME=PATH")).map(|(n, p)| make::Package::read(n, Path::new(p))))
        .collect::<Result<Result<Vec<_>, _>, _>>()??;
    for line in make::make(version.parse()?, &last, &packages, &key, Path::new(out))? {
        println!("{line}");
    }
    Ok(())
}
