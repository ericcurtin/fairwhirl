// SPDX-License-Identifier: Apache-2.0
//! Draws icons, medals and hole plans while packing. A phone needs seconds of all its cores for them.

use crate::{
    Result,
    ink::{self, Piece},
    util::write,
};
use fairwhirl_texels::{Packed, join};
use std::path::Path;

/// Writes the pictures into a bundle and returns the names of the files.
pub fn put(bundle: &Path) -> Result<Vec<String>> {
    let course = &fairwhirl_content::courses()[0];
    let draw = |p: &Piece| {
        let c = p.draw(course);
        let packed = Packed::new(&c.bytes(), c.w as u32, c.h as u32, false).ok_or_else(|| format!("{p:?} has an odd size"))?;
        Ok((format!("{p:?}"), packed))
    };
    let mut out = vec![];
    for (file, all) in [("drawn/first.bin", ink::first()), ("drawn/later.bin", ink::later(course))] {
        let made: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = all.iter().map(|p| s.spawn(move || draw(p))).collect();
            jobs.into_iter()
                .map(|j| j.join().unwrap_or_else(|_| Err("a thread stopped".to_string())))
                .collect::<std::result::Result<_, String>>()
        })?;
        write(&bundle.join(file), join(&made))?;
        out.push(file.to_string());
    }
    Ok(out)
}
