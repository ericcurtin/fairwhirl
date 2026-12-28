// SPDX-License-Identifier: Apache-2.0
//! Fetches what is missing and puts files together.

use crate::{
    Control, FORM, Fault, File, Head, Home, List, PIECES, Patch, Result, Sum, Version, Web, cut, home,
    list::{MOST_HEAD, MOST_LIST},
    patch,
    sum::Summer,
    system,
};
use fairwhirl_pack::{Kind, Reader};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

/// Breaks without a single new byte, after which it is left for another time.
const TRIES: u32 = 4;
/// Less than this in a minute counts as a break, too.
const LEAST: u64 = 32 << 10;

/// A file on a server, or a part of one.
pub struct Want<'a> {
    pub url: &'a str,
    pub at: u64,
    pub bytes: u64,
    pub sha256: Sum,
}

fn beside(p: &Path, end: &str) -> PathBuf {
    let mut n = p.as_os_str().to_owned();
    n.push(end);
    n.into()
}

/// Fetches it to `to`. What was there when it broke off is kept for the next time. The file only has
/// its name when all of it is right.
pub fn keep(web: &Web, w: &Want, to: &Path, c: &Control) -> Result {
    let right = |p: &Path| -> Result<bool> {
        let Ok(f) = fs::File::open(p) else { return Ok(false) };
        Ok(f.metadata()?.len() == w.bytes && Sum::read(f, || c.step().map(|_| ()))? == w.sha256)
    };
    if right(to)? {
        c.done.fetch_add(w.bytes, Relaxed);
        return Ok(());
    }
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    let part = beside(to, ".part");
    // Not for appending: Windows would not let it start again from nothing.
    let mut f = fs::OpenOptions::new().create(true).write(true).truncate(false).open(&part)?;
    let mut have = f.seek(SeekFrom::End(0))?;
    if have > w.bytes {
        have = empty(&mut f)?;
    }
    c.done.fetch_add(have, Relaxed);
    // What came may be wrong as a whole, when the file has changed since the last time.
    for left in (0..3).rev() {
        fill(web, w, &mut f, &mut have, c)?;
        f.sync_all()?;
        if right(&part)? {
            drop(f);
            return Ok(fs::rename(part, to)?);
        }
        c.done.fetch_sub(have, Relaxed);
        have = empty(&mut f)?;
        if left > 0 {
            c.sleep(Duration::from_secs(1))?;
        }
    }
    drop(f);
    fs::remove_file(&part)?;
    Err(Fault::Bad(format!("{} is not what the list says", w.url)))
}

fn empty(f: &mut fs::File) -> Result<u64> {
    f.set_len(0)?;
    Ok(f.seek(SeekFrom::Start(0))?)
}

/// Asks for the rest until all is here. Each time from the first address on, because the one it leads
/// to is only good for a while.
fn fill(web: &Web, w: &Want, f: &mut fs::File, have: &mut u64, c: &Control) -> Result {
    let mut tries = 0;
    while *have < w.bytes {
        c.step()?;
        let before = *have;
        match some(web, w, f, have, c) {
            Err(Fault::Net(e)) => {
                tries = if *have > before { 0 } else { tries + 1 };
                if tries >= TRIES {
                    return Err(Fault::Net(e));
                }
                c.sleep(Duration::from_secs(1 << tries))?;
            }
            r => r?,
        }
    }
    Ok(())
}

fn some(web: &Web, w: &Want, f: &mut fs::File, have: &mut u64, c: &Control) -> Result {
    let net = |e: io::Error| Fault::Net(e.to_string());
    let early = || Fault::Net("it ended too soon".into());
    let mut a = web.get(w.url, Some((w.at + *have, w.bytes - *have)))?;
    let mut buf = vec![0; 64 << 10];
    // A server may only know whole files. What comes before is read and forgotten.
    let mut skip = (w.at + *have).checked_sub(a.from).ok_or(Fault::Net("the server sent another part".into()))?;
    while skip > 0 {
        c.step()?;
        let most = skip.min(buf.len() as u64) as usize;
        match a.body.read(&mut buf[..most]).map_err(net)? {
            0 => return Err(early()),
            n => skip -= n as u64,
        }
    }
    let (mut minute, mut then) = (Instant::now(), *have);
    while *have < w.bytes {
        if c.step()? {
            // The game has held it up, not the network.
            (minute, then) = (Instant::now(), *have);
        } else if minute.elapsed() > Duration::from_secs(60) {
            if *have - then < LEAST {
                return Err(Fault::Net("too slow".into()));
            }
            (minute, then) = (Instant::now(), *have);
        }
        let most = (w.bytes - *have).min(buf.len() as u64) as usize;
        let n = a.body.read(&mut buf[..most]).map_err(net)?;
        if n == 0 {
            return Err(early());
        }
        f.write_all(&buf[..n])?;
        *have += n as u64;
        c.done.fetch_add(n as u64, Relaxed);
    }
    Ok(())
}

/// A newer version.
pub struct News {
    pub version: Version,
    pub list: List,
}

pub struct Updater {
    pub web: Web,
    /// The address of all releases.
    pub releases: String,
    pub keys: Vec<&'static str>,
    /// Which package this is.
    pub package: String,
    pub own: Version,
}

/// Where the pieces are on this computer.
#[derive(Default)]
struct Have {
    files: Vec<PathBuf>,
    pieces: HashMap<Sum, (usize, u64)>,
    whole: HashMap<Sum, usize>,
    /// Programs, also those inside of a package: the file, where and how long.
    programs: HashMap<Sum, (PathBuf, u64, u64)>,
}

impl Have {
    fn look(l: &List, home: &Home, own: Version, c: &Control) -> Result<Self> {
        let mut h = Self::default();
        for path in l.files.iter().filter_map(|f| home.have(own, f)) {
            let (mut s, n) = (Summer::new(), h.files.len());
            let mut each: Vec<Summer> = Vec::new();
            let parts = cut::file(&mut fs::File::open(&path)?, |i, at, p| {
                s.add(p);
                each.resize_with(each.len().max(i + 1), Summer::new);
                each[i].add(p);
                h.pieces.entry(Sum::of(p)).or_insert((n, at));
                c.step().map(|_| ())
            })?;
            for (p, s) in parts.iter().zip(each).filter(|p| matches!(p.0.kind, Kind::Arm | Kind::Intel)) {
                h.programs.insert(s.end(), (path.clone(), p.at, p.bytes));
            }
            h.whole.insert(s.end(), n);
            h.files.push(path);
        }
        Ok(h)
    }
}

/// One package being put together.
struct Work<'a> {
    list: &'a List,
    have: Have,
    /// The block and the place in it of every piece of the list.
    pieces: Vec<(usize, usize, Sum, usize)>,
    blocks: PathBuf,
    /// Blocks that are being unpacked: which one, how far, and the rest of it.
    open: Vec<(usize, usize, Reader<BufReader<fs::File>>)>,
}

impl<'a> Work<'a> {
    fn new(list: &'a List, have: Have, blocks: PathBuf) -> Self {
        let mut pieces = Vec::new();
        for (n, b) in list.blocks.iter().enumerate() {
            let mut at = 0;
            for (s, len) in &b.pieces {
                pieces.push((n, at, *s, *len as usize));
                at += *len as usize;
            }
        }
        Self { list, have, pieces, blocks, open: Vec::new() }
    }

    /// Files that have to be written, not only linked.
    fn fresh(&self) -> impl Iterator<Item = &File> {
        self.list.files.iter().filter(|f| f.program || !self.have.whole.contains_key(&f.sha256))
    }

    /// Numbers of blocks with something that is not here.
    fn missing(&self) -> Vec<usize> {
        let mut need = BTreeSet::new();
        for p in self.fresh().flat_map(|f| &f.pieces) {
            let (block, _, sum, _) = self.pieces[*p as usize];
            if !self.have.pieces.contains_key(&sum) {
                need.insert(block);
            }
        }
        need.into_iter().collect()
    }

    /// The patches from a program that is here to the one in this block, if they are smaller.
    fn way(&self, n: usize) -> Option<Vec<&'a Patch>> {
        let b = &self.list.blocks[n];
        let (mut way, mut to) = (Vec::new(), b.whole?);
        while !self.have.programs.contains_key(&to) {
            let p = self.list.patches.iter().find(|p| p.to == to && !way.contains(p))?;
            (to, _) = (p.from, way.push(p));
        }
        way.reverse();
        Some(way).filter(|w| w.iter().map(|p| p.bytes).sum::<u64>() < b.bytes)
    }

    /// Makes the program of a block out of the one that is here.
    fn rebuild(&mut self, n: usize, way: &[&Patch], c: &Control) -> Result {
        let b = &self.list.blocks[n];
        let mut now: Option<PathBuf> = None;
        for p in way {
            let (old, at, len) = self.have.programs[&p.from].clone();
            let path = self.path(p.to).with_extension("program");
            let packed = BufReader::new(fs::File::open(self.path(p.sha256))?);
            let mut out = BufWriter::new(fs::File::create(&path)?);
            patch::apply(fs::File::open(old)?, (at, len), Reader::new(packed, p.unpacked, p.window), &mut out, p.size, c)?;
            out.flush()?;
            drop(out);
            if Sum::read(fs::File::open(&path)?, || c.step().map(|_| ()))? != p.to {
                return Err(Fault::Bad("a program did not come out as it should".into()));
            }
            self.have.programs.insert(p.to, (path.clone(), 0, p.size));
            // The one in the middle was only needed for this.
            now.replace(path).map_or(Ok(()), fs::remove_file)?;
        }
        let Some(path) = now else { return Ok(()) };
        let mut at = 0;
        for (sum, len) in &b.pieces {
            self.have.pieces.entry(*sum).or_insert((self.have.files.len(), at));
            at += *len as u64;
        }
        self.have.files.push(path);
        Ok(())
    }

    fn path(&self, sum: Sum) -> PathBuf {
        self.blocks.join(sum.to_string())
    }

    /// A piece out of a block. They are mostly wanted in the order they are packed in.
    fn unpack(&mut self, n: usize, at: usize, to: &mut [u8], c: &Control) -> Result {
        let i = match self.open.iter().position(|o| o.0 == n && o.1 <= at) {
            Some(i) => i,
            None => {
                let b = &self.list.blocks[n];
                let f = BufReader::new(fs::File::open(self.path(b.sha256))?);
                self.open.retain(|o| o.0 != n);
                self.open.truncate(1);
                self.open.insert(0, (n, 0, Reader::new(f, b.unpacked(), b.window)));
                0
            }
        };
        let (_, now, r) = &mut self.open[i];
        let bad = |e: io::Error| Fault::Bad(format!("a block: {e}"));
        while *now < at {
            c.step()?;
            let most = to.len().min(at - *now);
            r.read_exact(&mut to[..most]).map_err(bad)?;
            *now += most;
        }
        r.read_exact(to).map_err(bad)?;
        *now += to.len();
        Ok(())
    }

    /// Writes one file of the list and checks it.
    fn write(&mut self, f: &File, out: &mut dyn Write, c: &Control) -> Result {
        let (mut all, mut buf) = (Summer::new(), vec![0; cut::MOST]);
        let mut open: Option<(usize, fs::File)> = None;
        for p in &f.pieces {
            c.step()?;
            let (block, at, sum, len) = self.pieces[*p as usize];
            buf.resize(len, 0);
            if let Some(&(n, from)) = self.have.pieces.get(&sum) {
                if open.as_ref().is_none_or(|o| o.0 != n) {
                    open = Some((n, fs::File::open(&self.have.files[n])?));
                }
                let Some((_, r)) = &mut open else { unreachable!() };
                r.seek(SeekFrom::Start(from))?;
                r.read_exact(&mut buf)?;
            } else {
                self.unpack(block, at, &mut buf, c)?;
            }
            let piece = &buf[..];
            if Sum::of(piece) != sum {
                return Err(Fault::Bad(format!("a piece of {}", f.path)));
            }
            all.add(piece);
            out.write_all(piece)?;
        }
        if all.end() == f.sha256 { Ok(()) } else { Err(Fault::Bad(f.path.clone())) }
    }
}

/// Takes away blocks of versions that were never finished.
fn sweep(dir: &Path, keep: &[Sum]) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !keep.iter().any(|s| name.starts_with(&s.to_string())) {
            fs::remove_file(e.path()).ok();
        }
    }
}

impl Updater {
    /// What the newest release says, if it is newer than this one.
    pub fn newest(&self) -> Result<Option<Head>> {
        let text = self.web.small(&format!("{}/latest/download/update.txt", self.releases), MOST_HEAD)?;
        Ok(Some(Head::read(&text, &self.keys)?).filter(|h| h.version > self.own))
    }

    /// The newest version, if it is newer than this one and not in `bad`.
    pub fn look(&self, bad: &[Version]) -> Result<Option<News>> {
        let Some(head) = self.newest()?.filter(|h| !bad.contains(&h.version)) else { return Ok(None) };
        let version = head.version;
        let known = head.packages.get(&self.package).and_then(|l| l.iter().find(|n| n.form == FORM));
        let Some(n) = known else { return Ok(None) };
        if !crate::list::safe(&n.file) || n.file.contains('/') {
            return Err(Fault::Bad(format!("the name {:?}", n.file)));
        }
        let text = self.web.small(&format!("{}/download/v{version}/{}", self.releases, n.file), n.bytes.min(MOST_LIST))?;
        if Sum::of(&text) != n.sha256 {
            return Err(Fault::Bad(format!("{} is not what update.txt says", n.file)));
        }
        let list = List::read(&text, n)?;
        if list.version != version || list.package != self.package {
            return Err(Fault::Bad(format!("{} belongs to something else", n.file)));
        }
        Ok(Some(News { version, list }))
    }

    /// How many bytes [`load`](Self::load) would fetch.
    pub fn size(&self, n: &News, home: &Home, c: &Control) -> Result<u64> {
        let w = Work::new(&n.list, Have::look(&n.list, home, self.own, c)?, home.work.join("blocks"));
        let each = |n: usize| w.way(n).map_or(w.list.blocks[n].bytes, |p| p.iter().map(|p| p.bytes).sum());
        Ok(w.missing().into_iter().map(each).sum())
    }

    /// Fetches the new version and puts it beside this one, ready for the next start.
    pub fn load(&self, n: &News, home: &Home, c: &Control) -> Result {
        let _alone = home.alone()?;
        if home.ready() == Some(n.version) {
            return Ok(());
        }
        home.writable()?;
        home.clear(n.version)?;
        let (mut w, need) = self.fetch(n, home, c)?;
        let done = self.build(&mut w, home, c).and_then(|_| home.test(&n.list));
        if let Err(e) = done {
            home.clear(n.version).ok();
            return Err(if matches!(e, Fault::Room(_)) { Fault::Room(need) } else { e });
        }
        home.set_ready(n.version)?;
        home.sweep();
        Ok(())
    }

    /// Fetches the new version, a package of one file, and gives it to `to`, which is asked for when
    /// all is here. What was fetched stays until [`Home::sweep`].
    pub fn hand_over<W: Write>(&self, n: &News, home: &Home, c: &Control, to: impl FnOnce(u64) -> Result<W>) -> Result<W> {
        let _alone = home.alone()?;
        let (mut w, _) = self.fetch(n, home, c)?;
        let mut out = to(n.list.program().bytes)?;
        w.write(n.list.program(), &mut out, c)?;
        Ok(out)
    }

    /// Gets all blocks that are needed. Also says how much room it takes.
    fn fetch<'a>(&self, n: &'a News, home: &Home, c: &Control) -> Result<(Work<'a>, u64)> {
        let mut w = Work::new(&n.list, Have::look(&n.list, home, self.own, c)?, home.work.join("blocks"));
        let (short, mut long): (Vec<_>, Vec<_>) = w.missing().into_iter().map(|n| (n, w.way(n))).partition(|b| b.1.is_some());
        let patches = || short.iter().flat_map(|b| b.1.iter().flatten().copied());
        let blocks = &n.list.blocks;
        let load: u64 = long.iter().map(|b| blocks[b.0].bytes).chain(patches().map(|p| p.bytes)).sum();
        // A program that is made out of an old one is there twice for a moment.
        let write: u64 = w.fresh().map(|f| f.bytes).chain(short.iter().map(|b| blocks[b.0].unpacked() * 2)).sum();
        c.done.store(0, Relaxed);
        c.all.store(load, Relaxed);
        // Both may be on the same disk. A little more, so that nothing else gets into trouble.
        let need = load + write + (64 << 20);
        fs::create_dir_all(&home.work)?;
        let beside = home.program.parent().filter(|_| home.kind != home::Kind::System).unwrap_or(&home.work);
        for d in [&*home.work, beside] {
            if system::room(d).is_some_and(|r| r < need) {
                return Err(Fault::Room(need));
            }
        }
        let wanted: Vec<Sum> = long.iter().map(|b| blocks[b.0].sha256).chain(patches().map(|p| p.sha256)).collect();
        sweep(&w.blocks, &wanted);
        let get = |w: &Work, release: Version, at: u64, bytes: u64, sha256: Sum| {
            let url = format!("{}/download/v{release}/{PIECES}", self.releases);
            keep(&self.web, &Want { url: &url, at, bytes, sha256 }, &w.path(sha256), c)
        };
        for p in patches() {
            get(&w, p.release, p.at, p.bytes, p.sha256)?;
        }
        for (n, way) in &short {
            match w.rebuild(*n, way.as_deref().unwrap_or_default(), c) {
                Ok(()) => {}
                Err(Fault::Bad(_)) => {
                    // Then the long way.
                    c.all.fetch_add(blocks[*n].bytes, Relaxed);
                    long.push((*n, None));
                }
                Err(e) => return Err(e),
            }
        }
        for (n, _) in &long {
            let b = &blocks[*n];
            get(&w, b.release, b.at, b.bytes, b.sha256)?;
        }
        Ok((w, need))
    }

    fn build(&self, w: &mut Work, home: &Home, c: &Control) -> Result {
        for f in &w.list.files {
            let to = home.place(w.list.version, f);
            fs::create_dir_all(to.parent().unwrap_or(&to))?;
            if let (false, Some(n)) = (f.program, w.have.whole.get(&f.sha256)) {
                // The same file under two names needs its room only once.
                if fs::hard_link(&w.have.files[*n], &to).is_ok() {
                    continue;
                }
            }
            let mut out = fs::File::create(&to)?;
            w.write(f, &mut out, c)?;
            if f.program {
                // Rights as before, such as "may be started".
                out.set_permissions(fs::metadata(home.main())?.permissions())?;
            }
            out.sync_all()?;
        }
        Ok(())
    }
}
