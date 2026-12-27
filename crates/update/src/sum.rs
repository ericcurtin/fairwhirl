// SPDX-License-Identifier: Apache-2.0
use crate::Result;
use ring::digest::{Context, SHA256, digest};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::{fmt, io::Read};

/// A SHA-256 checksum.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sum([u8; 32]);

impl Sum {
    pub fn of(bytes: &[u8]) -> Self {
        Self::end(digest(&SHA256, bytes))
    }

    /// Of all that is left in `r`. `each` is called for every part.
    pub fn read(mut r: impl Read, mut each: impl FnMut() -> Result) -> Result<Self> {
        let (mut s, mut buf) = (Summer::new(), vec![0; 256 << 10]);
        loop {
            each()?;
            match r.read(&mut buf)? {
                0 => return Ok(s.end()),
                n => s.add(&buf[..n]),
            }
        }
    }

    fn end(d: ring::digest::Digest) -> Self {
        let mut s = [0; 32];
        s.copy_from_slice(d.as_ref());
        Self(s)
    }

    fn parse(s: &str) -> Option<Self> {
        let mut v = [0; 32];
        if s.len() != 64 || !s.is_ascii() {
            return None;
        }
        for (i, b) in v.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[i * 2..][..2], 16).ok()?;
        }
        Some(Self(v))
    }
}

/// A sum that grows.
pub struct Summer(Context);

impl Summer {
    pub fn new() -> Self {
        Self(Context::new(&SHA256))
    }
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    pub fn end(self) -> Sum {
        Sum::end(self.0.finish())
    }
}

impl fmt::Display for Sum {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}
impl fmt::Debug for Sum {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self}")
    }
}
impl Serialize for Sum {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'a> Deserialize<'a> for Sum {
    fn deserialize<D: Deserializer<'a>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::parse(&s).ok_or_else(|| D::Error::custom("not a checksum"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_read_and_written() {
        let s = Sum::of(b"abc");
        assert_eq!(s.to_string(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(Sum::parse(&s.to_string()), Some(s));
        assert_eq!(Sum::read(&b"abc"[..], || Ok(())).unwrap(), s);
        for bad in ["", "ba78", &"g".repeat(64), &"é".repeat(32)] {
            assert_eq!(Sum::parse(bad), None);
        }
    }
}
