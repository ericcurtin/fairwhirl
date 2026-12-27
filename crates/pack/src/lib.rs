// SPDX-License-Identifier: Apache-2.0
//! One way of packing for everything that is sent over the internet: xz (LZMA2). It gave the
//! smallest files of all that we tried and has no loss. How a file was packed stands in it, so
//! only the packing side has to know what kind of thing it is.

#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

use alloc::{vec, vec::Vec};
use lzma_rust2::{Action, Status, XzStream};

/// How far back a file may refer. That much memory is needed to unpack it.
pub const WINDOW: u32 = 8 << 20;
/// For computers only.
pub const WIDE: u32 = 64 << 20;

/// Not packed by us, damaged, larger or smaller than was said, or with too large a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bad;

impl core::fmt::Display for Bad {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str("cannot be unpacked")
    }
}
impl core::error::Error for Bad {}

/// Unpacks in small steps.
struct Unpacker {
    xz: XzStream,
    left: u64,
    end: bool,
}

impl Unpacker {
    fn new(bytes: u64, window: u32) -> Self {
        // The window and a little for the tables, in kB. Checked before anything is taken.
        Self { xz: XzStream::new_mem_limit(false, window / 1024 + 1024), left: bytes, end: false }
    }

    /// How much was read and how much was written.
    fn step(&mut self, from: &[u8], to: &mut [u8], last: bool) -> Result<(usize, usize), Bad> {
        // One byte more than there may be shows that there is too much.
        let most = to.len().min(self.left.saturating_add(1).try_into().unwrap_or(usize::MAX));
        let action = if last { Action::Finish } else { Action::Run };
        let r = self.xz.process(from, &mut to[..most], action).map_err(|_| Bad)?;
        self.left = self.left.checked_sub(r.bytes_produced as u64).ok_or(Bad)?;
        self.end = r.status == Status::StreamEnd;
        if self.end && self.left > 0 {
            return Err(Bad);
        }
        Ok((r.bytes_consumed, r.bytes_produced))
    }
}

/// Unpacks a whole file of which the size is known.
pub fn unpack(packed: &[u8], bytes: usize) -> Result<Vec<u8>, Bad> {
    let (mut u, mut at) = (Unpacker::new(bytes as u64, WINDOW), 0);
    let mut all = Vec::new();
    let mut part = vec![0; bytes.clamp(1, 256 << 10)];
    while !u.end {
        let (read, wrote) = u.step(&packed[at..], &mut part, true)?;
        if read == 0 && wrote == 0 && !u.end {
            return Err(Bad);
        }
        at += read;
        all.extend_from_slice(&part[..wrote]);
    }
    if at == packed.len() { Ok(all) } else { Err(Bad) }
}

#[cfg(feature = "std")]
mod stream {
    use super::*;
    use std::io::{Error, ErrorKind, Read, Result};

    /// Unpacks what comes out of another reader.
    pub struct Reader<R> {
        from: R,
        u: Unpacker,
        buf: Vec<u8>,
        at: usize,
        len: usize,
        dry: bool,
    }

    impl<R: Read> Reader<R> {
        pub fn new(from: R, bytes: u64, window: u32) -> Self {
            Self { from, u: Unpacker::new(bytes, window), buf: vec![0; 64 << 10], at: 0, len: 0, dry: false }
        }
    }

    impl<R: Read> Read for Reader<R> {
        fn read(&mut self, to: &mut [u8]) -> Result<usize> {
            let bad = || Error::new(ErrorKind::InvalidData, Bad);
            if to.is_empty() {
                return Ok(0);
            }
            while !self.u.end {
                if self.at == self.len && !self.dry {
                    (self.at, self.len) = (0, self.from.read(&mut self.buf)?);
                    self.dry = self.len == 0;
                }
                let (read, wrote) = self.u.step(&self.buf[self.at..self.len], to, self.dry).map_err(|_| bad())?;
                self.at += read;
                if wrote > 0 {
                    return Ok(wrote);
                }
                if read == 0 && self.dry && !self.u.end {
                    return Err(bad());
                }
            }
            Ok(0)
        }
    }
}
#[cfg(feature = "std")]
pub use stream::Reader;

#[cfg(feature = "make")]
mod make {
    use super::*;
    use lzma_rust2::{CheckType, FilterType, LzmaOptions, XzOptions, XzWriter};
    use std::io::Write;

    /// What is packed. Each kind has its own settings, which only change the size.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        Plain,
        /// Blocks of 16 bytes for graphics chips, see the crate `fairwhirl-texels`.
        Pictures,
        /// Numbers of four bytes.
        Models,
        /// Numbers of two bytes.
        Heights,
        Arm,
        Intel,
    }

    impl Kind {
        /// Looks at the first bytes, never at the name.
        pub fn of(b: &[u8]) -> Self {
            let two = |at: usize| b.get(at..at + 2).map(|v| u16::from_le_bytes([v[0], v[1]]));
            let pe = b.get(60..64).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize);
            let machine = if b.get(8..11) == Some(b"AI\x02") {
                // An AppImage begins like a program, but nearly all of it is packed.
                None
            } else if b.starts_with(b"\x7fELF") {
                two(18)
            } else if b.starts_with(b"MZ") && b.get(pe..pe + 4) == Some(b"PE\0\0") {
                two(pe + 4)
            } else if b.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) {
                two(4)
            } else {
                None
            };
            match machine {
                // As ELF, Windows and Apple number them.
                Some(183 | 0xAA64 | 12) => Self::Arm,
                Some(62 | 0x8664 | 7) => Self::Intel,
                _ if b.starts_with(b"FWTX") => Self::Pictures,
                _ if b.starts_with(b"glTF") => Self::Models,
                _ => Self::Plain,
            }
        }
    }

    /// Packs as small as it can. The same bytes always give the same file.
    pub fn pack(raw: &[u8], kind: Kind, window: u32) -> Vec<u8> {
        let (lc, lp, pb) = match kind {
            Kind::Plain | Kind::Intel => (3, 0, 2),
            Kind::Pictures => (0, 4, 4),
            Kind::Models => (0, 2, 2),
            Kind::Heights => (0, 1, 1),
            Kind::Arm => (2, 2, 2),
        };
        let mut o = XzOptions::with_preset(9);
        // No larger than needed, because the reader takes as much.
        let window = window.min(raw.len().next_multiple_of(64 << 10).max(64 << 10).try_into().unwrap_or(window));
        o.lzma_options = LzmaOptions { dict_size: window, lc, lp, pb, nice_len: LzmaOptions::NICE_LEN_MAX, ..o.lzma_options };
        // Tests are in a hurry.
        if cfg!(debug_assertions) {
            let LzmaOptions { mode, mf, depth_limit, .. } = LzmaOptions::with_preset(1);
            o.lzma_options = LzmaOptions { mode, mf, depth_limit, nice_len: 64, ..o.lzma_options };
        }
        o.set_check_sum_type(CheckType::Crc32);
        match kind {
            Kind::Arm => o.prepend_pre_filter(FilterType::BcjArm64, 0),
            Kind::Intel => o.prepend_pre_filter(FilterType::BcjX86, 0),
            _ => {}
        }
        let mut w = XzWriter::new(Vec::new(), o).expect("the settings are right");
        w.write_all(raw).and_then(|_| w.finish()).expect("memory takes everything")
    }
}
#[cfg(feature = "make")]
pub use make::{Kind, pack};
