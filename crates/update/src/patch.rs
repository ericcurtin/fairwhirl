// SPDX-License-Identifier: Apache-2.0
//! Makes a new program out of an old one. Nearly every address in it has moved a little, so no piece
//! is the same, but what has changed is small. The way of bsdiff: numbers that say how much to take
//! from the old one with small differences added, how much is new, and where to go on in the old one.

use crate::{Control, Fault, Result};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};

/// Reads the old program from `at` on, `len` bytes of it, and writes the new one of `size` bytes.
pub fn apply(
    old: impl Read + Seek,
    (at, len): (u64, u64),
    mut patch: impl Read,
    out: &mut dyn Write,
    size: u64,
    c: &Control,
) -> Result {
    let bad = || Fault::Bad("a difference makes no sense".into());
    let mut old = BufReader::with_capacity(64 << 10, old);
    old.seek(SeekFrom::Start(at))?;
    let (mut pos, mut done) = (0_u64, 0_u64);
    let (mut new, mut own) = (vec![0; 64 << 10], vec![0; 64 << 10]);
    while done < size {
        let mut n = [0; 24];
        patch.read_exact(&mut n).map_err(|_| bad())?;
        let n = |i: usize| u64::from_le_bytes([n[i], n[i + 1], n[i + 2], n[i + 3], n[i + 4], n[i + 5], n[i + 6], n[i + 7]]);
        let (mix, add, jump) = (n(0), n(8), n(16));
        if mix > size - done || add > size - done - mix || mix > len.saturating_sub(pos) {
            return Err(bad());
        }
        for (mut left, with) in [(mix, true), (add, false)] {
            while left > 0 {
                c.step()?;
                let some = left.min(new.len() as u64) as usize;
                patch.read_exact(&mut new[..some]).map_err(|_| bad())?;
                if with {
                    old.read_exact(&mut own[..some])?;
                    new[..some].iter_mut().zip(&own).for_each(|(a, b)| *a = a.wrapping_add(*b));
                }
                out.write_all(&new[..some])?;
                left -= some as u64;
            }
        }
        done += mix + add;
        // The highest bit says backwards.
        let (far, back) = (jump & !(1 << 63), jump >> 63 == 1);
        let next = if back { (pos + mix).checked_sub(far) } else { (pos + mix).checked_add(far) };
        let next = next.filter(|n| *n <= len).ok_or_else(bad)?;
        old.seek_relative(next as i64 - (pos + mix) as i64)?;
        pos = next;
    }
    if patch.read(&mut [0; 1])? == 0 { Ok(()) } else { Err(bad()) }
}

#[cfg(all(test, feature = "make"))]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Like a program: numbers that all go up by a little when something is put in.
    fn program(n: u32, more: u32) -> Vec<u8> {
        let put = |i: u32| if i > n / 3 { more } else { 0 };
        (0..n).flat_map(|i| (i.wrapping_mul(0x9E37) / 7 + put(i)).to_le_bytes()).chain(vec![7; more as usize * 40]).collect()
    }

    #[test]
    fn the_new_one_comes_out_of_the_old_one() {
        for (a, b) in [(program(50_000, 0), program(50_300, 9)), (vec![], program(100, 1)), (program(100, 1), vec![5])] {
            let mut p = Vec::new();
            bsdiff::diff(&a, &b, &mut p).unwrap();
            let around = [&[1; 77][..], &a, &[2; 99]].concat();
            let go = |p: &[u8], size: u64| {
                let mut out = Vec::new();
                apply(Cursor::new(&around), (77, a.len() as u64), p, &mut out, size, &Control::default()).map(|_| out)
            };
            assert!(go(&p, b.len() as u64).unwrap() == b);
            for bad in [&p[..p.len() - 1], &[&p[..], &[0; 24]].concat(), b"nonsense"] {
                assert!(go(bad, b.len() as u64).is_err());
            }
            assert!(go(&p, b.len() as u64 + 1).is_err());
            // Broken numbers never read or write where they should not. The sum afterwards finds the rest.
            for i in 0..24 {
                let mut q = p.clone();
                q[i] ^= 0xFF;
                assert!(go(&q, b.len() as u64).is_ok_and(|n| n.len() == b.len()) || go(&q, b.len() as u64).is_err());
            }
        }
    }
}
