// SPDX-License-Identifier: Apache-2.0
//! Courses that are fetched one by one: a signed list, and one packed file for each. They lie in a
//! folder of the player, and play without a network from then on.

use crate::{
    Control, Fault, Result, Sum, Want, Web, keep,
    list::{safe, signed},
    system,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
};

/// The release that the list and the files belong to. Its files are added, never changed.
pub const RELEASE: &str = "courses";
/// The list there, and in the folder of the player.
pub const LIST: &str = "courses.txt";
/// A packed course has this ending.
pub const END: &str = "fwcourse";
const MOST_LIST: u64 = 1 << 20;
/// No course is larger.
const MOST: u64 = 200 << 20;
/// Left free on the disk, so that nothing else gets into trouble.
const SPARE: u64 = 32 << 20;

/// A course that can be fetched.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub place: String,
    #[serde(default)]
    pub holes: usize,
    #[serde(default)]
    pub par: u32,
    /// Metres from the back tees.
    #[serde(default)]
    pub long: f64,
    /// Goes up with every change.
    pub version: u32,
    /// Of the packing. Older games cannot open newer ones.
    pub format: u32,
    pub bytes: u64,
    pub sha256: Sum,
    /// The file for phones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<Small>,
    /// Whether that is the one to fetch.
    #[serde(skip)]
    pub small: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Small {
    pub bytes: u64,
    pub sha256: Sum,
}

/// The list: its signature on the first line, then this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Offers {
    /// Goes up with every list, so that no old one is given out as the newest.
    pub number: u64,
    pub courses: Vec<Offer>,
}

impl Offer {
    /// Each version has a file of its own, so no half of one is ever joined to another.
    pub fn file(&self) -> String {
        format!("{}-{}.{END}", self.id, self.version)
    }

    /// Its name where it comes from.
    fn remote(&self) -> String {
        format!("{}-{}{}.{END}", self.id, self.version, if self.small { "-phone" } else { "" })
    }
}

impl Offers {
    pub fn read(text: &[u8], keys: &[&str]) -> Result<Self> {
        let bad = |s: &str| Fault::Bad(format!("{LIST}: {s}"));
        let all: Self = serde_json::from_slice(signed(text, keys)?).map_err(|e| bad(&e.to_string()))?;
        let good = |o: &Offer| {
            let id = !o.id.is_empty() && o.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            let sizes = [Some(o.bytes), o.phone.as_ref().map(|p| p.bytes)];
            id && safe(&o.file()) && sizes.into_iter().flatten().all(|b| (1..=MOST).contains(&b)) && !o.name.trim().is_empty()
        };
        if all.courses.iter().all(good) { Ok(all) } else { Err(bad("a course in it makes no sense")) }
    }

    /// What there is for this kind of device.
    pub fn fit(mut self, phone: bool) -> Self {
        if phone {
            let small = |mut o: Offer| {
                let s = o.phone.clone()?;
                (o.bytes, o.sha256, o.small) = (s.bytes, s.sha256, true);
                Some(o)
            };
            self.courses = self.courses.into_iter().filter_map(small).collect();
        }
        self
    }
}

/// The id and the version in the name of a file.
fn parts(name: &str) -> Option<(&str, u32)> {
    let (id, version) = name.strip_suffix(END)?.strip_suffix('.')?.rsplit_once('-')?;
    Some((id, version.parse().ok()?))
}

/// The place where courses come from, and the folder where they go.
pub struct Shop {
    pub web: Web,
    /// `https://.../releases`
    pub releases: String,
    pub keys: Vec<&'static str>,
    pub dir: PathBuf,
}

impl Shop {
    fn url(&self, file: &str) -> String {
        format!("{}/download/{RELEASE}/{file}", self.releases)
    }

    /// The newest list. It is kept for the next time without a network.
    pub fn look(&self) -> Result<Offers> {
        let text = self.web.small(&self.url(LIST), MOST_LIST)?;
        let new = Offers::read(&text, &self.keys)?;
        if let Some(old) = kept(&self.dir, &self.keys).filter(|old| old.number > new.number) {
            return Ok(old);
        }
        // Without it one only has to ask again.
        fs::create_dir_all(&self.dir).and_then(|_| fs::write(self.dir.join(LIST), &text)).ok();
        Ok(new)
    }

    /// Fetches a course, or the rest of it. Older versions of it stay until the new one is there.
    pub fn load(&self, o: &Offer, c: &Control) -> Result<PathBuf> {
        fs::create_dir_all(&self.dir).map_err(|_| Fault::Place(self.dir.clone()))?;
        let to = self.dir.join(o.file());
        c.done.store(0, Relaxed);
        c.all.store(o.bytes, Relaxed);
        let need = o.bytes.saturating_sub(begun(&self.dir, o)) + SPARE;
        if !to.exists() && system::room(&self.dir).is_some_and(|r| r < need) {
            return Err(Fault::Room(need));
        }
        let done = keep(&self.web, &Want { url: &self.url(&o.remote()), at: 0, bytes: o.bytes, sha256: o.sha256 }, &to, c);
        done.map_err(|e| if matches!(e, Fault::Room(_)) { Fault::Room(need) } else { e })?;
        sweep(&self.dir, &o.id, Some(o.version))?;
        Ok(to)
    }
}

/// The list of the last time.
pub fn kept(dir: &Path, keys: &[&str]) -> Option<Offers> {
    Offers::read(&fs::read(dir.join(LIST)).ok()?, keys).ok()
}

/// The courses that are there as a whole, with their versions.
pub fn have(dir: &Path) -> Vec<(String, u32)> {
    let names = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned());
    names.filter_map(|n| parts(&n).map(|(id, v)| (id.to_string(), v))).collect()
}

/// How many bytes of a course came before it broke off.
pub fn begun(dir: &Path, o: &Offer) -> u64 {
    fs::metadata(dir.join(o.file() + ".part")).map_or(0, |m| m.len().min(o.bytes))
}

/// Deletes a course and what has begun of it.
pub fn delete(dir: &Path, id: &str) -> Result {
    sweep(dir, id, None)
}

/// Whatever there is of a course but this version.
fn sweep(dir: &Path, id: &str, but: Option<u32>) -> Result {
    for f in fs::read_dir(dir)?.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let whole = name.strip_suffix(".part").unwrap_or(&name);
        if parts(whole).is_some_and(|(i, v)| i == id && Some(v) != but) {
            fs::remove_file(f.path())?;
        }
    }
    Ok(())
}
