// SPDX-License-Identifier: MIT OR Apache-2.0
//! Shaders that were turned into SPIR-V when the program was packed, so that a phone need not.
//!
//! [`list_in`] writes down every stage of every pipeline that is asked for. [`forge`] composes
//! what is on such a list without a graphics card. [`Pack`] holds what came of it. A stage is
//! found by a [`Key`] over all that went into it, so an old pack is never wrong, only useless.

use crate::ShaderCacheError;
use alloc::collections::{BTreeMap, BTreeSet};
use bevy_platform::collections::HashMap;
use core::{fmt, hash::Hash, ops::Range, str::FromStr};
use std::{
    fs::File,
    io::Write,
    path::Path,
    sync::{Mutex, OnceLock},
};

/// Which part of a pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[expect(missing_docs, reason = "Enum variants are self-explanatory")]
pub enum Stage {
    Vertex,
    Fragment,
    Compute,
}

const STAGES: [(Stage, &str); 3] = [
    (Stage::Vertex, "vertex"),
    (Stage::Fragment, "fragment"),
    (Stage::Compute, "compute"),
];

/// What a pipeline asks of one of its shaders.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wish {
    /// Path of the shader.
    pub shader: String,
    /// Part of the pipeline.
    pub stage: Stage,
    /// Name of the function, unless there is only one.
    pub entry: Option<String>,
    /// Definitions that are on. Only those the sources mention.
    pub flags: BTreeSet<String>,
    /// Definitions with a value, the same.
    pub constants: BTreeMap<String, String>,
    /// Group, binding and length of the array, 0 for none.
    pub bindings: Vec<[u32; 3]>,
    /// Memory of a workgroup begins as zeros.
    pub zero: bool,
}

/// `vertex PATH ENTRY zero | FLAG .. | NAME=VALUE .. | group.binding.length ..`
impl fmt::Display for Wish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stage = STAGES
            .iter()
            .find(|s| s.0 == self.stage)
            .map_or("", |s| s.1);
        let entry = self.entry.as_deref().unwrap_or("-");
        let zero = if self.zero { "zero" } else { "any" };
        write!(f, "{stage} {} {entry} {zero} |", self.shader)?;
        self.flags.iter().try_for_each(|x| write!(f, " {x}"))?;
        write!(f, " |")?;
        self.constants
            .iter()
            .try_for_each(|(k, v)| write!(f, " {k}={v}"))?;
        write!(f, " |")?;
        self.bindings
            .iter()
            .try_for_each(|[g, b, n]| write!(f, " {g}.{b}.{n}"))
    }
}

impl FromStr for Wish {
    type Err = String;
    fn from_str(line: &str) -> Result<Self, String> {
        let read = || {
            let mut parts = line.split('|').map(str::split_whitespace);
            let mut head = parts.next()?;
            let name = head.next()?;
            let stage = STAGES.iter().find(|s| s.1 == name)?.0;
            let shader = head.next()?.to_string();
            let entry = head.next().filter(|e| *e != "-").map(str::to_string);
            let zero = head.next()? == "zero";
            let flags = parts.next()?.map(str::to_string).collect();
            let value = |x: &str| x.split_once('=').map(|(k, v)| (k.into(), v.into()));
            let constants = parts.next()?.map(value).collect::<Option<_>>()?;
            let binding = |x: &str| {
                let mut n = x.split('.').map(str::parse);
                Some([n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?])
            };
            let bindings = parts.next()?.map(binding).collect::<Option<_>>()?;
            Some(Self {
                shader,
                stage,
                entry,
                flags,
                constants,
                bindings,
                zero,
            })
        };
        read().ok_or_else(|| alloc::format!("not a line of a shader list: {line}"))
    }
}

/// Changes with everything that goes into a stage.
pub type Key = u128;

/// Changes when the way from source to SPIR-V does.
const RECIPE: &str = "1";

pub(crate) fn digest(what: &impl Hash) -> u128 {
    use core::hash::Hasher;
    let half = |salt: u64| {
        #[expect(deprecated, reason = "the default hasher may change between compilers")]
        let mut h = core::hash::SipHasher::new_with_keys(salt, 0x5eed);
        what.hash(&mut h);
        u128::from(h.finish())
    };
    half(1) << 64 | half(2)
}

/// `sources` are paths and contents, both as digests.
pub(crate) fn key(wish: &Wish, mut sources: Vec<u128>) -> Key {
    sources.sort_unstable();
    digest(&(RECIPE, env!("CARGO_PKG_VERSION"), wish.to_string(), sources))
}

/// Finished stages in one file.
#[derive(Default)]
pub struct Pack {
    bytes: Vec<u8>,
    places: HashMap<Key, (String, Range<usize>)>,
}

const MARK: &[u8; 8] = b"stages 1";

impl Pack {
    /// Adds the name of the function and its SPIR-V.
    pub fn add(&mut self, key: Key, entry: &str, words: &[u32]) {
        if self.places.contains_key(&key) {
            return;
        }
        if self.bytes.is_empty() {
            self.bytes.extend(MARK);
        }
        let size = (words.len() * 4) as u32;
        self.bytes.extend(key.to_le_bytes());
        self.bytes.extend((entry.len() as u32).to_le_bytes());
        self.bytes.extend(size.to_le_bytes());
        self.bytes.extend(entry.as_bytes());
        let from = self.bytes.len();
        self.bytes
            .extend(words.iter().flat_map(|w| w.to_le_bytes()));
        self.places
            .insert(key, (entry.into(), from..self.bytes.len()));
    }

    /// Reads what [`Pack::bytes`] gave.
    pub fn read(bytes: Vec<u8>) -> Option<Self> {
        let mut places = HashMap::default();
        let mut at = MARK.len();
        if bytes.get(..at)? != MARK {
            return None;
        }
        while at < bytes.len() {
            let key = Key::from_le_bytes(bytes.get(at..at + 16)?.try_into().ok()?);
            let size = |i: usize| {
                let four = bytes.get(i..i + 4)?.try_into().ok()?;
                Some(u32::from_le_bytes(four) as usize)
            };
            let (name, code) = (size(at + 16)?, size(at + 20)?);
            let from = at + 24 + name;
            let entry = core::str::from_utf8(bytes.get(at + 24..from)?).ok()?;
            at = from.checked_add(code).filter(|a| *a <= bytes.len())?;
            places.insert(key, (entry.into(), from..at));
        }
        Some(Self { bytes, places })
    }

    /// The whole file.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// How many stages there are.
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub(crate) fn find(&self, key: Key) -> Option<(&str, &[u8])> {
        let (entry, place) = self.places.get(&key)?;
        Some((entry, &self.bytes[place.clone()]))
    }
}

static PACK: OnceLock<Pack> = OnceLock::new();

/// Uses this pack from now on. Call it before the first shader is asked for.
pub fn ship(pack: Pack) {
    let _ = PACK.set(pack);
}

pub(crate) fn pack() -> Option<&'static Pack> {
    PACK.get()
}

static LIST: OnceLock<Mutex<(File, BTreeSet<String>)>> = OnceLock::new();

/// Writes every shader that is there and every wish into this file, one a line.
pub fn list_in(file: &Path) -> std::io::Result<()> {
    let _ = LIST.set(Mutex::new((File::create(file)?, BTreeSet::new())));
    Ok(())
}

pub(crate) fn listing() -> bool {
    LIST.get().is_some()
}

pub(crate) fn list(line: String) {
    if let Some(Ok(mut l)) = LIST.get().map(Mutex::lock)
        && l.1.insert(line.clone())
    {
        let _ = writeln!(l.0, "{line}");
    }
}

/// Adds a line for the reader.
pub fn note(what: impl FnOnce() -> String) {
    if listing() {
        list(alloc::format!("# {}", what()));
    }
}

/// A wish as source for the renderer.
pub struct Forged {
    /// What it is found by.
    pub key: Key,
    /// WGSL with everything in it.
    pub source: String,
}

/// Composes one wish. `sources` are paths and texts of all shaders on the list.
pub struct Forge(crate::ShaderCache<(), ()>);

impl Forge {
    /// Takes in all shaders, by path and text.
    pub fn new(sources: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut cache = crate::ShaderCache::new((), |_, _, _| Ok(()));
        for (i, (path, text)) in sources.into_iter().enumerate() {
            let uuid = bevy_asset::uuid::Uuid::from_u128(i as u128);
            let shader = crate::Shader::from_wesl(text, path);
            cache.set_shader(bevy_asset::AssetId::Uuid { uuid }, shader);
        }
        Self(cache)
    }

    /// Fails when the wish does not fit the sources any more.
    pub fn compose(&mut self, wish: &Wish) -> Result<Forged, ShaderCacheError> {
        self.0.forge(wish)
    }
}
