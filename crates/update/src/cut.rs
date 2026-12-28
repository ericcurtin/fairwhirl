// SPDX-License-Identifier: Apache-2.0
//! Cuts a file where its content says so. What has not changed gives the same pieces, wherever it
//! moved to. Another way of cutting would still work, but everybody would fetch everything once.

use crate::Result;
use fairwhirl_pack::Kind;
use std::io::{self, Read, Seek, SeekFrom};

pub const LEAST: usize = 32 << 10;
pub const MOST: usize = 512 << 10;
/// After that a cut comes every 128 kB on average.
const MASK: u64 = !0 << (64 - 17);

/// A number for each byte, always the same ones.
const GEAR: [u64; 256] = {
    let (mut all, mut i, mut s) = ([0; 256], 0, 0x9E37_79B9_7F4A_7C15_u64);
    while i < 256 {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        all[i] = z ^ (z >> 31);
        i += 1;
    }
    all
};

/// Length of the first piece. `b` holds [`MOST`] bytes, or all that is left.
fn first(b: &[u8]) -> usize {
    let mut h = 0_u64;
    // The last 64 bytes decide.
    for (i, x) in b.iter().enumerate().take(MOST).skip(LEAST - 64) {
        h = (h << 1).wrapping_add(GEAR[*x as usize]);
        if i >= LEAST && h & MASK == 0 {
            return i + 1;
        }
    }
    b.len().min(MOST)
}

/// A stretch of a file that is one kind of thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub at: u64,
    pub bytes: u64,
}

/// Entries of a zip that are smaller than this go with what is before them.
const LARGE: u64 = 64 << 10;
const MOST_LIST: usize = 16 << 20;

/// The parts of a file: one, or in a zip such as an Android package its programs, pictures and the
/// rest. Those who make an update and those who fetch it have to find the same ones.
pub fn parts(f: &mut (impl Read + Seek)) -> io::Result<Vec<Part>> {
    let bytes = f.seek(SeekFrom::End(0))?;
    let head = piece(f, 0, bytes.min(4096) as usize)?;
    let whole = vec![Part { kind: Kind::of(&head), at: 0, bytes }];
    if !head.starts_with(b"PK\x03\x04") {
        return Ok(whole);
    }
    Ok(zip(f, bytes)?.unwrap_or(whole))
}

fn piece(f: &mut (impl Read + Seek), at: u64, n: usize) -> io::Result<Vec<u8>> {
    let mut b = vec![0; n];
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(&mut b)?;
    Ok(b)
}

fn number(b: &[u8], at: usize, n: usize) -> Option<u64> {
    b.get(at..at + n).map(|v| v.iter().rev().fold(0, |all, x| all << 8 | *x as u64))
}

fn zip(f: &mut (impl Read + Seek), bytes: u64) -> io::Result<Option<Vec<Part>>> {
    let tail = bytes.min(65_557);
    let end = piece(f, bytes - tail, tail as usize)?;
    let Some(i) = end.windows(4).rposition(|w| w == b"PK\x05\x06") else { return Ok(None) };
    let (Some(size), Some(at)) = (number(&end, i + 12, 4), number(&end, i + 16, 4)) else { return Ok(None) };
    if at + size > bytes || size as usize > MOST_LIST {
        return Ok(None);
    }
    let list = piece(f, at, size as usize)?;
    // Where each entry begins, how large it is, and whether it is as it was.
    let (mut entries, mut i) = (Vec::new(), 0);
    while list.get(i..i + 4) == Some(b"PK\x01\x02") {
        let n = |o, n| number(&list, i + o, n).unwrap_or(0);
        entries.push((n(42, 4), n(20, 4), n(10, 2) == 0));
        i += 46 + (n(28, 2) + n(30, 2) + n(32, 2)) as usize;
    }
    entries.sort_unstable();
    let mut cuts = vec![(0, Kind::Plain)];
    let mut after = None;
    for (at, size, stored) in entries {
        if at + 30 > bytes {
            return Ok(None);
        }
        let head = piece(f, at, 30)?;
        let data = at + 30 + number(&head, 26, 2).unwrap_or(0) + number(&head, 28, 2).unwrap_or(0);
        if data + size > bytes {
            return Ok(None);
        }
        let last = cuts[cuts.len() - 1].1;
        let kind = match (stored, size >= LARGE) {
            (_, false) => after.map_or(last, |_| Kind::Plain),
            (true, true) => Kind::of(&piece(f, data, size.min(4096) as usize)?),
            (false, true) => Kind::Plain,
        };
        // A program is alone, from its first byte to its last.
        if let Some(end) = after.take() {
            cuts.push((end, kind));
        }
        if matches!(kind, Kind::Arm | Kind::Intel) {
            cuts.push((data, kind));
            after = Some(data + size);
        } else if kind != cuts[cuts.len() - 1].1 {
            cuts.push((at, kind));
        }
    }
    cuts.extend(after.map(|end| (end, Kind::Plain)));
    let ends = cuts.iter().skip(1).map(|c| c.0).chain([bytes]);
    let parts = cuts.iter().zip(ends).map(|(c, end)| Part { kind: c.1, at: c.0, bytes: end.saturating_sub(c.0) });
    let parts: Vec<Part> = parts.filter(|p| p.bytes > 0).collect();
    Ok(Some(parts).filter(|p| p.iter().map(|p| p.bytes).sum::<u64>() == bytes))
}

/// Cuts a whole file, part by part. Calls `each` with the number of the part, where it is and what
/// it is.
pub fn file(f: &mut (impl Read + Seek), mut each: impl FnMut(usize, u64, &[u8]) -> Result) -> Result<Vec<Part>> {
    let all = parts(f)?;
    for (i, p) in all.iter().enumerate() {
        f.seek(SeekFrom::Start(p.at))?;
        cut(f.by_ref().take(p.bytes), |at, b| each(i, p.at + at, b))?;
    }
    Ok(all)
}

/// Calls `each` with every piece and where it begins.
fn cut(mut r: impl Read, mut each: impl FnMut(u64, &[u8]) -> Result) -> Result {
    let mut buf = vec![0; MOST * 4];
    let (mut from, mut to, mut at, mut end) = (0, 0, 0_u64, false);
    loop {
        if to - from < MOST && !end {
            buf.copy_within(from..to, 0);
            (from, to) = (0, to - from);
            while to < buf.len() && !end {
                match r.read(&mut buf[to..]) {
                    Ok(0) => end = true,
                    Ok(n) => to += n,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(e.into()),
                }
            }
        }
        if from == to {
            return Ok(());
        }
        let n = first(&buf[from..to]);
        each(at, &buf[from..from + n])?;
        (from, at) = (from + n, at + n as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sum;
    use std::collections::HashSet;

    /// Noise that is always the same.
    fn noise(n: usize, seed: u64) -> Vec<u8> {
        let mut s = seed;
        std::iter::repeat_with(|| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (s >> 56) as u8
        })
        .take(n)
        .collect()
    }

    fn pieces(b: &[u8]) -> Vec<(u64, Vec<u8>)> {
        let mut v = Vec::new();
        cut(b, |at, p| {
            v.push((at, p.to_vec()));
            Ok(())
        })
        .unwrap();
        v
    }

    #[test]
    fn pieces_make_the_whole() {
        for n in [0, 1, LEAST, MOST, MOST * 4, 5_000_000] {
            let b = noise(n, 1);
            let p = pieces(&b);
            assert_eq!(p.iter().flat_map(|p| p.1.clone()).collect::<Vec<_>>(), b);
            assert!(p.iter().all(|(at, p)| b[*at as usize..].starts_with(p) && p.len() <= MOST));
        }
        assert_eq!(pieces(&vec![0; MOST * 3]).len(), 3);
    }

    /// A zip with nothing packed: names and what is in them.
    fn zipped(all: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let (mut z, mut list) = (Vec::new(), Vec::new());
        for (name, b) in all {
            let (at, n, size) = (z.len() as u32, name.len() as u16, b.len() as u32);
            z.extend(b"PK\x03\x04");
            z.extend([0; 14]);
            z.extend([size.to_le_bytes(), size.to_le_bytes()].concat());
            z.extend([n.to_le_bytes(), [0; 2]].concat());
            z.extend(name.bytes());
            z.extend(b);
            list.extend(b"PK\x01\x02");
            list.extend([0; 16]);
            list.extend([size.to_le_bytes(), size.to_le_bytes()].concat());
            list.extend(n.to_le_bytes());
            list.extend([0; 12]);
            list.extend(at.to_le_bytes());
            list.extend(name.bytes());
        }
        let (at, size) = (z.len() as u32, list.len() as u32);
        z.extend(list);
        z.extend(b"PK\x05\x06");
        z.extend([0; 8]);
        z.extend([size.to_le_bytes(), at.to_le_bytes()].concat());
        z.extend([0; 2]);
        z
    }

    #[test]
    fn a_zip_has_parts() {
        let with = |head: &[u8], n, seed| [head, &noise(n, seed)].concat();
        let elf = [&b"\x7fELF"[..], &[0; 14], &[183, 0]].concat();
        let (so, art) = (with(&elf, 300_001, 1), with(b"FWTX", 200_000, 2));
        let make = |so: &Vec<u8>| {
            zipped(&[
                ("a.xml", vec![1; 500]),
                ("lib.so", so.clone()),
                ("1.jpg", art.clone()),
                ("small", vec![2; 100]),
                ("2.jpg", art.clone()),
                ("x.ogg", with(b"OggS", 100_000, 3)),
            ])
        };
        let z = make(&so);
        let p = parts(&mut io::Cursor::new(&z)).unwrap();
        let kinds: Vec<Kind> = p.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Plain, Kind::Arm, Kind::Pictures, Kind::Plain]);
        assert_eq!((&z[p[1].at as usize..][..so.len()], p[1].bytes), (&so[..], so.len() as u64));
        // Another program of another size: the pictures are known.
        let pieces = |z: &Vec<u8>| {
            let mut v = Vec::new();
            file(&mut io::Cursor::new(z), |i, _, b| {
                v.push((i, Sum::of(b)));
                Ok(())
            })
            .unwrap();
            v
        };
        let (a, b) = (pieces(&z), pieces(&make(&with(&elf, 333_333, 4))));
        let new: Vec<usize> = b.iter().filter(|p| !a.contains(p)).map(|p| p.0).collect();
        assert!(new.iter().all(|i| *i != 2), "{new:?}");
        // Anything strange is one part.
        for n in [z.len() - 5, 5000, 40] {
            assert_eq!(parts(&mut io::Cursor::new(&z[..n])).unwrap().len(), 1);
        }
    }

    #[test]
    fn a_change_stays_small() {
        let a = noise(8_000_000, 2);
        let mut b = a.clone();
        b.splice(3_000_000..3_000_010, noise(777, 3));
        let have: HashSet<Sum> = pieces(&a).iter().map(|p| Sum::of(&p.1)).collect();
        let new: usize = pieces(&b).iter().filter(|p| !have.contains(&Sum::of(&p.1))).map(|p| p.1.len()).sum();
        assert!(new < 2 * MOST, "{new} bytes are new");
    }
}
