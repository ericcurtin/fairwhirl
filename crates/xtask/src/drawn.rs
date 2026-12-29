// SPDX-License-Identifier: Apache-2.0
//! Draws icons, medals and hole plans while packing. A phone needs seconds of all its cores for them.

use crate::{
    Result,
    ink::{self, Piece},
    strong,
    util::write,
};
use fairwhirl_content::Course;
use fairwhirl_texels::join;
use std::path::Path;

/// Draws all pieces and puts them one behind the other.
fn draw(course: &Course, all: &[Piece]) -> Result<Vec<u8>> {
    let one = |p: &Piece| {
        let c = p.draw(course);
        let packed =
            strong::pack(&c.bytes(), c.w as u32, c.h as u32, false, false).ok_or_else(|| format!("{p:?} has an odd size"))?;
        Ok((format!("{p:?}"), packed))
    };
    let made: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = all.iter().map(|p| s.spawn(move || one(p))).collect();
        jobs.into_iter()
            .map(|j| j.join().unwrap_or_else(|_| Err("a thread stopped".to_string())))
            .collect::<std::result::Result<_, String>>()
    })?;
    Ok(join(&made))
}

/// The plans of a packed course, to lie in its file.
pub fn plans(course: &Course) -> Result<Vec<u8>> {
    draw(course, &(0..course.holes.len()).map(Piece::Plan).collect::<Vec<_>>())
}

/// Writes the pictures into a bundle and returns the names of the files.
pub fn put(bundle: &Path) -> Result<Vec<String>> {
    let course = &fairwhirl_content::courses()[0];
    let mut out = vec![];
    let mut later = ink::later(course);
    // A packed course brings its plans.
    if bundle.join("courses").is_dir() {
        later.retain(|p| !matches!(p, Piece::Plan(_)));
    }
    for (file, all) in [("drawn/first.bin", ink::first()), ("drawn/later.bin", later)] {
        write(&bundle.join(file), draw(course, &all)?)?;
        out.push(file.to_string());
    }
    Ok(out)
}
