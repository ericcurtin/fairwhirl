// SPDX-License-Identifier: Apache-2.0
//! What a release says about itself.

use crate::{Fault, Result, Sum, cut, keys};
use fairwhirl_pack::{WIDE, WINDOW};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fmt,
    path::{Component, Path},
    str::FromStr,
};

/// Where the releases are. Builds for tests know another place.
pub const RELEASES: &str = match option_env!("FAIRWHIRL_TEST_RELEASES") {
    Some(r) => r,
    None => "https://github.com/ericcurtin/fairwhirl/releases",
};

/// The new pieces of a release, in one file.
pub const PIECES: &str = "fairwhirl-pieces.bin";

/// How lists are written and pieces packed now. If that ever changes, a release has both the old and
/// the new kind of list for a while, and everybody takes the one they know.
pub const FORM: &str = "xz-1";

/// Largest `update.txt` and largest list, so that nobody can fill the memory.
pub const MOST_HEAD: u64 = 64 << 10;
pub const MOST_LIST: u64 = 16 << 20;
/// The largest window a block may ask for here.
const MOST_WINDOW: u32 = if cfg!(any(target_os = "android", target_os = "ios")) { WINDOW } else { WIDE };

/// Such as 0.1.32.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl FromStr for Version {
    type Err = Fault;
    fn from_str(s: &str) -> Result<Self> {
        let mut n = s.split('.').map(|p| p.parse::<u32>().ok().filter(|v| v.to_string() == p));
        match (n.next(), n.next(), n.next(), n.next()) {
            (Some(Some(a)), Some(Some(b)), Some(Some(c)), None) => Ok(Self(a, b, c)),
            _ => Err(Fault::Bad(format!("{s:?} is not a version"))),
        }
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}
impl Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'a> Deserialize<'a> for Version {
    fn deserialize<D: serde::Deserializer<'a>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// `update.txt`: the signature of the rest on the first line, then this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub version: Version,
    /// The lists of each package, by its short name such as `windows-x86_64`.
    pub packages: BTreeMap<String, Vec<Named>>,
}

/// A list in a file of the same release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    /// See [`FORM`].
    pub form: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: Sum,
    /// How large it is when unpacked.
    pub unpacked: u64,
}

/// The rest of a text, if one of the keys has signed it. The signature is its first line.
pub fn signed<'a>(text: &'a [u8], keys: &[&str]) -> Result<&'a [u8]> {
    let bad = |s: &str| Fault::Bad(s.into());
    let end = text.iter().position(|b| *b == b'\n').ok_or(bad("no signature"))?;
    let first = std::str::from_utf8(&text[..end]).map_err(|_| bad("no signature"))?;
    if keys::signed(keys, &text[end + 1..], first) { Ok(&text[end + 1..]) } else { Err(bad("wrong signature")) }
}

impl Head {
    pub fn read(text: &[u8], keys: &[&str]) -> Result<Self> {
        serde_json::from_slice(signed(text, keys)?).map_err(|e| Fault::Bad(format!("update.txt: {e}")))
    }
}

/// One package: its files and the pieces they are made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    /// The same as in `update.txt`, and the name of the package.
    pub version: Version,
    pub package: String,
    pub files: Vec<File>,
    pub blocks: Vec<Block>,
    /// Shorter ways to a program for those who have an older one, the newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<Patch>,
}

/// What makes one program out of another, see `patch.rs`. It is packed and lies among the pieces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    /// The sums of the old and the new program, and the size of the new one.
    pub from: Sum,
    pub to: Sum,
    pub size: u64,
    pub release: Version,
    pub at: u64,
    pub bytes: u64,
    pub sha256: Sum,
    pub unpacked: u64,
    pub window: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub path: String,
    pub bytes: u64,
    pub sha256: Sum,
    /// The one that is started. In a package of one file it is that file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub program: bool,
    /// Numbers of pieces, counted through all blocks.
    pub pieces: Vec<u32>,
}

/// Some pieces packed together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// The release that has it, and where in [`PIECES`].
    pub release: Version,
    pub at: u64,
    pub bytes: u64,
    pub sha256: Sum,
    /// How much memory it takes to unpack.
    pub window: u32,
    /// The sum of all in it, if it is a program and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<Sum>,
    pub pieces: Vec<(Sum, u32)>,
}

impl Block {
    pub fn unpacked(&self) -> u64 {
        self.pieces.iter().map(|p| p.1 as u64).sum()
    }
}

/// A path that stays inside the folder it is joined to.
pub fn safe(p: &str) -> bool {
    !p.is_empty()
        && !p.contains(['\\', '"', ':'])
        && Path::new(p).components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.')))
}

impl List {
    /// Reads a list that was compared with its sum.
    pub fn read(packed: &[u8], n: &Named) -> Result<Self> {
        let bad = |s: String| Fault::Bad(format!("list: {s}"));
        let text = fairwhirl_pack::unpack(packed, n.unpacked.min(MOST_LIST) as usize).map_err(|e| bad(e.to_string()))?;
        let l: Self = serde_json::from_slice(&text).map_err(|e| bad(e.to_string()))?;
        let sizes: Vec<u64> = l.blocks.iter().flat_map(|b| &b.pieces).map(|p| p.1 as u64).collect();
        if l.files.iter().filter(|f| f.program).count() != 1 {
            return Err(bad("one program is needed".into()));
        }
        if l.patches.iter().any(|p| p.window > MOST_WINDOW)
            || l.blocks.iter().any(|b| b.window > MOST_WINDOW || b.pieces.iter().any(|p| p.1 as usize > cut::MOST))
        {
            return Err(bad("a block is too large".into()));
        }
        for f in &l.files {
            let all: Option<u64> = f.pieces.iter().map(|p| sizes.get(*p as usize)).sum();
            if !safe(&f.path) || all != Some(f.bytes) {
                return Err(bad(format!("{} is wrong", f.path)));
            }
        }
        Ok(l)
    }

    pub fn program(&self) -> &File {
        self.files.iter().find(|f| f.program).expect("checked when it was read")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let v = |s: &str| s.parse::<Version>().unwrap();
        assert!(v("0.1.10") > v("0.1.9") && v("0.2.0") > v("0.1.99") && v("1.0.0") > v("0.99.99"));
        assert_eq!(v("0.1.32").to_string(), "0.1.32");
        for bad in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.-3", "1.2.+3", "01.2.3", "1.2.3-a", "../1.2.3"] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
    }

    #[test]
    fn paths_stay_inside() {
        assert!(safe("assets/sky/day.jpg"));
        for p in ["", "/etc/x", "../x", "a/../../x", "a\\b", "C:/x", "C:x", ".git/x"] {
            assert!(!safe(p), "{p}");
        }
    }
}
