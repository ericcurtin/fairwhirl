// SPDX-License-Identifier: Apache-2.0
//! Makes the update of a release from its packages.

use crate::{
    Block, Control, FORM, Fault, File, Head, List, Named, PIECES, Patch, Result, Sum, Version, cut,
    list::{MOST_HEAD, MOST_LIST, safe},
    patch,
    sum::Summer,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use fairwhirl_pack::{self as pack, Kind, Reader, WIDE, WINDOW};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    io::{Cursor, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    thread,
};

/// Bytes in a block before it is packed. On computers it is all that is new of one kind, because
/// models have pictures in common that lie far apart: 55 MB in place of 82 for all models. Phones
/// have less memory, there more than 16 MB win hardly anything. A program is always one block.
const BLOCK: u64 = 16 << 20;
const LARGE: u64 = 1 << 30;

pub struct Key(Ed25519KeyPair);

impl Key {
    /// Reads what `openssl genpkey -algorithm ed25519` writes.
    pub fn read(pem: &str) -> Result<Self> {
        let bad = || Fault::Bad("not an ed25519 key".into());
        let inner: String = pem.lines().map(str::trim).filter(|l| !l.starts_with("---")).collect();
        let der = STANDARD.decode(inner).map_err(|_| bad())?;
        Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map(Self).map_err(|_| bad())
    }

    pub fn public(&self) -> String {
        STANDARD.encode(self.0.public_key())
    }

    pub fn sign(&self, text: &[u8]) -> Vec<u8> {
        let mut all = STANDARD.encode(self.0.sign(text)).into_bytes();
        all.push(b'\n');
        all.extend(text);
        all
    }
}

/// The lists of the last release, or none if there is no `update.txt`.
pub fn last(dir: &Path, keys: &[&str]) -> Result<Vec<List>> {
    let head = dir.join("update.txt");
    if !head.exists() {
        return Ok(Vec::new());
    }
    let read = |n: &Named| {
        let text = fs::read(dir.join(&n.file))?;
        if Sum::of(&text) == n.sha256 { List::read(&text, n) } else { Err(Fault::Bad(n.file.clone())) }
    };
    Head::read(&fs::read(head)?, keys)?.packages.values().flatten().filter(|n| n.form == FORM).map(read).collect()
}

/// A package and where its files are now.
pub struct Package {
    name: String,
    files: Vec<(String, PathBuf)>,
}

impl Package {
    pub fn read(name: &str, path: &Path) -> Result<Self> {
        let mut files = Vec::new();
        if path.is_dir() {
            walk(path, "", &mut files)?;
            files.sort();
        } else {
            files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), path.into()));
        }
        Ok(Self { name: name.into(), files })
    }

    fn program(&self, path: &str) -> bool {
        self.files.len() == 1 || matches!(path.rsplit('/').next(), Some("fairwhirl" | "fairwhirl.exe"))
    }
}

fn walk(dir: &Path, top: &str, all: &mut Vec<(String, PathBuf)>) -> Result {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = format!("{top}{}", e.file_name().to_string_lossy());
        if e.file_type()?.is_dir() {
            walk(&e.path(), &format!("{name}/"), all)?;
        } else if e.file_type()?.is_file() && safe(&name) {
            all.push((name, e.path()));
        } else {
            return Err(Fault::Bad(format!("{} cannot be in a list", e.path().display())));
        }
    }
    Ok(())
}

/// A piece and where it is now.
#[derive(Clone, Copy)]
struct Piece<'a> {
    sum: Sum,
    file: &'a Path,
    at: u64,
    len: u32,
}

/// A stretch of a file of a package.
struct Stretch<'a> {
    kind: Kind,
    sum: Sum,
    pieces: Vec<Piece<'a>>,
}

impl Stretch<'_> {
    /// Nearly everything in a program changes a little each time, and its filter needs it whole.
    fn whole(&self) -> bool {
        matches!(self.kind, Kind::Arm | Kind::Intel)
    }

    /// Whether this block is this program.
    fn is(&self, b: &Block) -> bool {
        b.pieces.iter().map(|p| p.0).eq(self.pieces.iter().map(|p| p.sum))
    }
}

struct Made<'a> {
    file: File,
    parts: Vec<Stretch<'a>>,
}

impl<'a> Made<'a> {
    fn new(path: &str, from: &'a Path, program: bool) -> Result<Self> {
        let (mut sum, mut bytes, mut all) = (Summer::new(), 0, Vec::<(Summer, Vec<Piece>)>::new());
        let kinds = cut::file(&mut fs::File::open(from)?, |i, at, b| {
            sum.add(b);
            bytes += b.len() as u64;
            all.resize_with(all.len().max(i + 1), || (Summer::new(), Vec::new()));
            all[i].0.add(b);
            all[i].1.push(Piece { sum: Sum::of(b), file: from, at, len: b.len() as u32 });
            Ok(())
        })?;
        all.resize_with(kinds.len(), || (Summer::new(), Vec::new()));
        let parts = kinds.iter().zip(all).map(|(p, (s, pieces))| Stretch { kind: p.kind, sum: s.end(), pieces }).collect();
        Ok(Self { file: File { path: path.into(), bytes, sha256: sum.end(), program, pieces: vec![] }, parts })
    }
}

/// Pieces that are packed together.
struct Group<'a> {
    kind: Kind,
    window: u32,
    pieces: Vec<Piece<'a>>,
}

impl Group<'_> {
    fn pack(&self) -> Result<Vec<u8>> {
        let mut raw = Vec::new();
        for p in &self.pieces {
            let mut f = fs::File::open(p.file)?;
            f.seek(SeekFrom::Start(p.at))?;
            f.take(p.len.into()).read_to_end(&mut raw)?;
        }
        let packed = pack::pack(&raw, self.kind, self.window);
        let mut back = Vec::new();
        Reader::new(&packed[..], raw.len() as u64, self.window).read_to_end(&mut back)?;
        if back == raw { Ok(packed) } else { Err(Fault::Bad("a block does not come back as it was".into())) }
    }
}

/// Has little memory.
fn phone(p: &Package) -> bool {
    p.name.starts_with("android")
}

fn megabytes(b: u64) -> String {
    format!("{:.2} MB", b as f64 / 1e6)
}

/// A new difference with its packed bytes, and those of older releases.
type Ways = (Option<(Vec<u8>, Patch)>, Vec<Patch>);

/// The way from the program that the last release of a package had to this one: the difference, if
/// there is any, and what led to that one.
fn difference(last: &List, f: &Stretch, get: &(dyn Fn(&Block) -> Result<Vec<u8>> + Sync)) -> Result<Ways> {
    // The first lists did not say which block is a program.
    let main = last.program();
    let first = |b: &&Block| b.unpacked() == main.bytes && b.pieces.len() == main.pieces.len();
    let old = last.blocks.iter().find(|b| b.whole.is_some()).map(|b| (b, b.whole));
    let (b, from) = old.or_else(|| last.blocks.iter().find(first).map(|b| (b, Some(main.sha256)))).unzip();
    let (Some(b), Some(from)) = (b, from.flatten()) else { return Err(Fault::Bad("the last one is not known".into())) };
    if from == f.sum {
        return Ok((None, last.patches.clone()));
    }
    let packed = get(b)?;
    let (mut old, mut new, mut raw) = (Vec::new(), Vec::new(), Vec::new());
    Reader::new(&packed[..], b.unpacked(), b.window).read_to_end(&mut old)?;
    if Sum::of(&packed) != b.sha256 || Sum::of(&old) != from {
        return Err(Fault::Bad("the last one is not what its list says".into()));
    }
    for p in &f.pieces {
        let mut file = fs::File::open(p.file)?;
        file.seek(SeekFrom::Start(p.at))?;
        file.take(p.len.into()).read_to_end(&mut new)?;
    }
    bsdiff::diff(&old, &new, &mut raw)?;
    let mut back = Vec::with_capacity(new.len());
    let all = (0, old.len() as u64);
    patch::apply(Cursor::new(&old), all, &raw[..], &mut back, new.len() as u64, &Control::default())?;
    if back != new {
        return Err(Fault::Bad("the difference does not lead to the new one".into()));
    }
    // Tried: the settings for models are the best ones here, too.
    let packed = pack::pack(&raw, Kind::Models, WINDOW);
    let p = Patch {
        from,
        to: f.sum,
        size: new.len() as u64,
        release: last.version,
        at: 0,
        bytes: packed.len() as u64,
        sha256: Sum::of(&packed),
        unpacked: raw.len() as u64,
        window: WINDOW,
    };
    Ok((Some((packed, p)), last.patches.clone()))
}

/// Writes the new pieces, a list for each package and `update.txt`. Says how large all is.
/// `get` fetches something that an older release has.
pub fn make(
    version: Version,
    last: &[List],
    packages: &[Package],
    key: &Key,
    out: &Path,
    get: &(dyn Fn(&Block) -> Result<Vec<u8>> + Sync),
) -> Result<Vec<String>> {
    fs::create_dir_all(out)?;
    let mut made = Vec::new();
    for p in packages {
        let files: Result<Vec<Made>> = p.files.iter().map(|(path, from)| Made::new(path, from, p.program(path))).collect();
        made.push((p, files?));
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    let old: Vec<&Block> = last.iter().flat_map(|l| &l.blocks).collect();
    for (p, files) in &made {
        let window = if phone(p) { WINDOW } else { WIDE };
        for f in files.iter().flat_map(|f| &f.parts).filter(|f| f.whole()) {
            match old.iter().find(|b| f.is(b)) {
                Some(b) if !blocks.contains(b) => blocks.push((*b).clone()),
                Some(_) => {}
                None => groups.push(Group { kind: f.kind, window, pieces: f.pieces.clone() }),
            }
        }
    }
    // Other old blocks stay in use while at least half of what they hold is needed.
    let rest = || made.iter().flat_map(|m| &m.1).flat_map(|f| &f.parts).filter(|f| !f.whole());
    let need: HashSet<Sum> = rest().flat_map(|f| &f.pieces).map(|p| p.sum).collect();
    let mut place: HashMap<Sum, usize> = HashMap::new();
    for b in old {
        let used: u64 = b.pieces.iter().filter(|p| need.contains(&p.0)).map(|p| p.1 as u64).sum();
        if used * 2 >= b.unpacked() && !blocks.contains(b) {
            b.pieces.iter().for_each(|p| _ = place.entry(p.0).or_insert(blocks.len()));
            blocks.push(b.clone());
        }
    }
    // The rest goes into new ones: each kind of thing into its own, and only together with what the
    // same packages need, so that nobody fetches something for others.
    let mut whose: HashMap<Sum, u64> = HashMap::new();
    for (i, (_, files)) in made.iter().enumerate() {
        for p in files.iter().flat_map(|f| &f.parts).filter(|f| !f.whole()).flat_map(|f| &f.pieces) {
            *whose.entry(p.sum).or_default() |= 1 << i;
        }
    }
    let phones = packages.iter().enumerate().filter(|p| phone(p.1)).fold(0, |all, p| all | 1 << p.0);
    let mut seen = HashSet::new();
    let mut open: Vec<(Kind, u64, u64, Vec<Piece>)> = Vec::new();
    for f in rest() {
        for p in f.pieces.iter().filter(|p| !place.contains_key(&p.sum)) {
            if !seen.insert(p.sum) {
                continue;
            }
            let i = open.iter().position(|o| (o.0, o.1) == (f.kind, whose[&p.sum])).unwrap_or_else(|| {
                open.push((f.kind, whose[&p.sum], 0, Vec::new()));
                open.len() - 1
            });
            let (kind, whose, full, pieces) = &mut open[i];
            let (most, window) = if *whose & phones != 0 { (BLOCK, WINDOW) } else { (LARGE, WIDE) };
            if *full + p.len as u64 > most {
                groups.push(Group { kind: *kind, window, pieces: std::mem::take(pieces) });
                *full = 0;
            }
            *full += p.len as u64;
            pieces.push(*p);
        }
    }
    groups.extend(open.into_iter().filter(|o| !o.3.is_empty()).map(|(kind, whose, _, pieces)| {
        let window = if whose & phones != 0 { WINDOW } else { WIDE };
        Group { kind, window, pieces }
    }));
    let mut store = fs::File::create(out.join(PIECES))?;
    let mut at = 0;
    for some in groups.chunks(thread::available_parallelism().map_or(4, |n| n.get())) {
        let packed: Vec<Result<Vec<u8>>> = thread::scope(|s| {
            let all: Vec<_> = some.iter().map(|g| s.spawn(|| g.pack())).collect();
            all.into_iter().map(|t| t.join().expect("packing")).collect()
        });
        for (g, packed) in some.iter().zip(packed) {
            let packed = packed?;
            store.write_all(&packed)?;
            let bytes = packed.len() as u64;
            let pieces: Vec<_> = g.pieces.iter().map(|p| (p.sum, p.len)).collect();
            if !matches!(g.kind, Kind::Arm | Kind::Intel) {
                pieces.iter().for_each(|p| _ = place.insert(p.0, blocks.len()));
            }
            let sha256 = Sum::of(&packed);
            blocks.push(Block { release: version, at, bytes, sha256, window: g.window, whole: None, pieces });
            at += bytes;
        }
    }
    // Shorter ways from the programs of the last release. It needs a lot of memory, so not all at once.
    let programs: Vec<(&str, &Stretch)> = made
        .iter()
        .flat_map(|(p, files)| files.iter().flat_map(|f| &f.parts).filter(|f| f.whole()).map(|f| (&*p.name, f)))
        .collect();
    for (_, f) in &programs {
        blocks.iter_mut().filter(|b| f.is(b)).for_each(|b| b.whole = Some(f.sum));
    }
    let mut ways: HashMap<Sum, Vec<Patch>> = HashMap::new();
    for some in programs.chunks(3) {
        let found: Vec<_> = thread::scope(|s| {
            let all: Vec<_> = some
                .iter()
                .map(|(name, f)| {
                    let l = last.iter().find(|l| l.package == *name);
                    s.spawn(move || l.map(|l| difference(l, f, get)))
                })
                .collect();
            all.into_iter().map(|t| t.join().expect("comparing")).collect()
        });
        for ((name, f), found) in some.iter().zip(found) {
            let (new, mut way) = match found {
                None => continue,
                Some(Ok(w)) => w,
                Some(Err(e)) => {
                    // Then this package takes the long way.
                    eprintln!("{name}: no difference to the last release: {e}");
                    continue;
                }
            };
            if let Some((packed, mut p)) = new {
                store.write_all(&packed)?;
                (p.release, p.at) = (version, at);
                at += p.bytes;
                way.insert(0, p);
            }
            // Too long a way is longer than the whole.
            let whole = blocks.iter().find(|b| f.is(b)).map_or(0, |b| b.bytes);
            let mut sum = 0;
            way.retain(|p| {
                sum += p.bytes;
                sum < whole / 2
            });
            ways.insert(f.sum, way);
        }
    }
    let mut said = vec![format!("{PIECES}: {}", megabytes(at))];
    let mut heads = BTreeMap::new();
    for (p, files) in made {
        let own = |f: &Stretch| blocks.iter().position(|b| f.is(b)).ok_or(Fault::Bad("a program is in no block".into()));
        let mut used = BTreeSet::new();
        for f in files.iter().flat_map(|f| &f.parts) {
            if f.whole() {
                used.insert(own(f)?);
            } else {
                used.extend(f.pieces.iter().map(|q| place[&q.sum]));
            }
        }
        // The number of the first piece of each block, and of every piece.
        let (mut first, mut number, mut n) = (HashMap::new(), HashMap::new(), 0);
        for b in &used {
            first.insert(*b, n);
            for q in &blocks[*b].pieces {
                if place.get(&q.0) == Some(b) {
                    number.entry(q.0).or_insert(n);
                }
                n += 1;
            }
        }
        let mut list = List { version, package: p.name.clone(), files: Vec::new(), blocks: Vec::new(), patches: Vec::new() };
        list.patches = files.iter().flat_map(|f| &f.parts).filter_map(|p| ways.get(&p.sum)).flatten().cloned().collect();
        for f in files {
            let mut pieces = Vec::new();
            for p in &f.parts {
                if p.whole() {
                    let from = first[&own(p)?];
                    pieces.extend(from..from + p.pieces.len() as u32);
                } else {
                    pieces.extend(p.pieces.iter().map(|q| number[&q.sum]));
                }
            }
            list.files.push(File { pieces, ..f.file });
        }
        list.blocks = used.iter().map(|b| blocks[*b].clone()).collect();
        let new: u64 = list.blocks.iter().filter(|b| b.release == version).map(|b| b.bytes).sum();
        let all: u64 = list.blocks.iter().map(|b| b.bytes).sum();
        let text = serde_json::to_vec(&list).map_err(|e| Fault::Bad(e.to_string()))?;
        let packed = pack::pack(&text, Kind::Plain, WINDOW);
        let file = format!("fairwhirl-{}.xz", p.name);
        let n =
            Named { form: FORM.into(), file, bytes: packed.len() as u64, sha256: Sum::of(&packed), unpacked: text.len() as u64 };
        if n.unpacked > MOST_LIST || List::read(&packed, &n)? != list {
            return Err(Fault::Bad(format!("the list of {}", p.name)));
        }
        fs::write(out.join(&n.file), &packed)?;
        let short = list.patches.first().map_or("none".into(), |p| megabytes(p.bytes));
        said.push(format!(
            "{}: {} new, {} in all, the list {}, from the last program {short}, {} ways",
            p.name,
            megabytes(new),
            megabytes(all),
            megabytes(n.bytes),
            list.patches.len()
        ));
        heads.insert(p.name.clone(), vec![n]);
    }
    let text = serde_json::to_vec(&Head { version, packages: heads }).map_err(|e| Fault::Bad(e.to_string()))?;
    let text = key.sign(&text);
    if text.len() as u64 > MOST_HEAD {
        return Err(Fault::Bad("update.txt is too large".into()));
    }
    fs::write(out.join("update.txt"), text)?;
    Ok(said)
}
