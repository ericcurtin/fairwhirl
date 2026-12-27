// SPDX-License-Identifier: Apache-2.0
//! Cuts a file where its content says so. What has not changed gives the same pieces, wherever it
//! moved to. Another way of cutting would still work, but everybody would fetch everything once.

use crate::Result;
use std::io::{self, Read};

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

/// Calls `each` with every piece and where it begins.
pub fn cut(mut r: impl Read, mut each: impl FnMut(u64, &[u8]) -> Result) -> Result {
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
