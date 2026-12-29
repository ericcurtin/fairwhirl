// SPDX-License-Identifier: Apache-2.0
//! Writes the books of real shots, see [`fairwhirl_core::shots`]. Only the thread that writes the saves comes here.

use bevy::platform::collections::HashMap;
use fairwhirl_core::shots::{MOST, RealShot, VERSION, head, tidy, version};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

/// So many lines more than are kept before a book is written anew.
const SPARE: usize = 5_000;

/// How many lines there are in each book. None: it is of a later version and stays as it is.
#[derive(Default)]
pub struct Shelf(HashMap<PathBuf, Option<usize>>);

impl Shelf {
    pub fn add(&mut self, path: &Path, s: &RealShot) -> io::Result<()> {
        let lines = match self.0.get(path) {
            Some(n) => *n,
            None => *self.0.entry(path.into()).insert(open(path)?).get(),
        };
        let Some(mut lines) = lines else { return Ok(()) };
        let mut f = File::options().append(true).open(path)?;
        f.write_all(s.line()?.as_bytes())?;
        f.sync_data()?;
        lines += 1;
        if lines > MOST + SPARE
            && let Some(text) = tidy(&fs::read_to_string(path)?)
        {
            lines = text.lines().count() - 1;
            put(path, &text)?;
        }
        self.0.insert(path.into(), Some(lines));
        Ok(())
    }

    /// Takes a book along with its player. One of a later version goes along too.
    pub fn copy(&mut self, from: &Path, to: &Path) {
        if fs::read_to_string(from).is_ok_and(|t| version(&t).is_some()) {
            fs::copy(from, to).ok();
            self.0.remove(to);
        }
    }
}

/// Makes the book ready for another line, and counts those it has.
fn open(path: &Path) -> io::Result<Option<usize>> {
    let text = match fs::read(path) {
        // A letter that broke on the way costs its line only.
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    match version(&text) {
        Some(v) if v > VERSION => return Ok(None),
        // The last line broke off when the game was ended.
        Some(_) if !text.ends_with('\n') => put(path, &(text.clone() + "\n"))?,
        Some(_) => {}
        None => {
            if !text.trim().is_empty() {
                fs::rename(path, path.with_extension("shots.damaged"))?;
            }
            put(path, &head())?;
            return Ok(Some(0));
        }
    }
    Ok(Some(text.lines().count() - 1))
}

/// Whole or not at all.
fn put(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("shots.tmp");
    let mut f = File::create(&part)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&part, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::{Club, Measured, Surface, Value, round::Outcome, shots};

    pub fn shot(at: i64) -> RealShot {
        let mut all = Measured::default();
        all.set(Value::BallSpeed, 60.0);
        all.guess(Value::Spin, 3000.0);
        RealShot {
            at,
            round: 7,
            course: "c".into(),
            hole: 1,
            par: 4,
            stroke: 1,
            practice: false,
            club: Club::Iron7,
            known: Default::default(),
            left_handed: true,
            from: Surface::Tee,
            end: Surface::Fairway,
            outcome: Outcome::InPlay,
            pin: 300.0,
            left: 150.0,
            rise: 0.0,
            aim: 0.0,
            wind: [0.0; 2],
            air: 1.2,
            lie_keeps: 1.0,
            monitor: "Approach R10".into(),
            again: false,
            out: false,
            all,
        }
    }

    #[test]
    fn a_book_survives_whatever_happens_to_it() {
        let d = std::env::temp_dir().join(format!("fairwhirl-shots-{}", std::process::id()));
        fs::remove_dir_all(&d).ok();
        let path = d.join("players").join("5.shots");
        let there = || shots::read(&fs::read_to_string(&path).unwrap()).unwrap().iter().map(|s| s.at).collect::<Vec<_>>();
        let mut shelf = Shelf::default();
        shelf.add(&path, &shot(1)).unwrap();
        shelf.add(&path, &shot(2)).unwrap();
        assert_eq!(there(), [1, 2]);
        // Broken off in the middle of a line, by a game that was ended.
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, &text[..text.len() - 30]).unwrap();
        let mut shelf = Shelf::default();
        shelf.add(&path, &shot(3)).unwrap();
        assert_eq!(there(), [1, 3]);
        // Along with an exported player and into another book.
        let away = d.join("Eric.fairwhirl-shots");
        shelf.copy(&path, &away);
        assert_eq!(fs::read(&away).unwrap(), fs::read(&path).unwrap());
        // One of a later version is never written to, and something else is put aside.
        fs::write(&path, "fairwhirl-shots 9\nabc\n").unwrap();
        Shelf::default().add(&path, &shot(4)).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "fairwhirl-shots 9\nabc\n");
        fs::write(&path, "nonsense").unwrap();
        Shelf::default().add(&path, &shot(5)).unwrap();
        assert_eq!((there(), path.with_extension("shots.damaged").exists()), (vec![5], true));
        fs::remove_dir_all(&d).ok();
    }
}
