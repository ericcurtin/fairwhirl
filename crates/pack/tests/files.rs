// SPDX-License-Identifier: Apache-2.0
//! What goes in comes out, to the byte.

use fairwhirl_pack::{Bad, Kind, Reader, WIDE, WINDOW, pack, unpack};
use std::io::Read;

fn stuff(n: usize) -> Vec<u8> {
    let mut s = 1_u64;
    (0..n)
        .map(|i| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            if i / 1000 % 3 == 0 { (s >> 60) as u8 } else { (i / 7) as u8 }
        })
        .collect()
}

const KINDS: [Kind; 6] = [Kind::Plain, Kind::Pictures, Kind::Models, Kind::Heights, Kind::Arm, Kind::Intel];

#[test]
fn nothing_is_lost() {
    for n in [0, 1, 3, 1000, 100_003, 3_000_000] {
        let raw = stuff(n);
        for k in KINDS {
            let p = pack(&raw, k, WINDOW);
            assert!(unpack(&p, n).as_ref() == Ok(&raw), "{k:?} {n}");
            assert!(n < 100_000 || p.len() < n * 2 / 3, "{k:?} {n} {}", p.len());
            let mut all = Vec::new();
            Reader::new(&p[..], n as u64, WINDOW).read_to_end(&mut all).unwrap();
            assert!(all == raw);
        }
    }
}

/// The real thing: this program itself, and every file named in `FAIRWHIRL_PACK_FILES`.
#[test]
fn programs_and_real_files() {
    let own = std::env::current_exe().unwrap().to_string_lossy().into_owned();
    let more = std::env::var("FAIRWHIRL_PACK_FILES").unwrap_or_default();
    for f in std::iter::once(&*own).chain(more.split_whitespace()) {
        let raw = std::fs::read(f).unwrap();
        let k = Kind::of(&raw);
        let (small, wide) = (pack(&raw, k, WINDOW), pack(&raw, k, WIDE));
        println!("{f}: {k:?}, {} bytes, {} packed, {} with a wide window", raw.len(), small.len(), wide.len());
        assert!(f != own || matches!(k, Kind::Arm | Kind::Intel));
        assert!(unpack(&small, raw.len()).unwrap() == raw);
        let mut all = Vec::new();
        Reader::new(&wide[..], raw.len() as u64, WIDE).read_to_end(&mut all).unwrap();
        assert!(all == raw);
    }
}

#[test]
fn bad_files_are_refused() {
    let raw = stuff(200_000);
    let p = pack(&raw, Kind::Plain, WINDOW);
    for n in [0, 1, raw.len() - 1, raw.len() + 1, usize::MAX] {
        assert_eq!(unpack(&p, n), Err(Bad), "{n}");
    }
    for n in 0..p.len().min(400) {
        assert_eq!(unpack(&p[..n * p.len() / 400], raw.len()), Err(Bad));
        let mut b = p.clone();
        b[n * p.len() / 400] ^= 0x10;
        assert_eq!(unpack(&b, raw.len()), Err(Bad), "{n}");
    }
    assert_eq!(unpack(&[&p[..], b"more"].concat(), raw.len()), Err(Bad));
    assert_eq!(unpack(b"", 0), Err(Bad));
    // More memory than allowed.
    let wide = pack(&stuff(9 << 20), Kind::Plain, WIDE);
    assert_eq!(unpack(&wide, 9 << 20), Err(Bad));
}
