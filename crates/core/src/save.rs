// SPDX-License-Identifier: Apache-2.0
//! Saved data as text: a line with the version and a checksum, then the data.

use alloc::{format, string::String};
use serde::{Serialize, de::DeserializeOwned};

pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// Written by a newer version of the game.
    Newer(u32),
    Broken,
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn pack<T: Serialize>(data: &T) -> serde_json::Result<String> {
    let body = serde_json::to_string(data)?;
    Ok(format!("fairwhirl {VERSION} {:016x}\n{body}\n", hash(body.as_bytes())))
}

pub fn unpack<T: DeserializeOwned>(text: &str) -> Result<T, Bad> {
    let (head, body) = text.split_once('\n').ok_or(Bad::Broken)?;
    let body = body.trim_end();
    let mut parts = head.split(' ');
    if parts.next() != Some("fairwhirl") {
        return Err(Bad::Broken);
    }
    let version: u32 = parts.next().and_then(|v| v.parse().ok()).ok_or(Bad::Broken)?;
    if version > VERSION {
        return Err(Bad::Newer(version));
    }
    let sum = parts.next().and_then(|v| u64::from_str_radix(v, 16).ok()).ok_or(Bad::Broken)?;
    if sum != hash(body.as_bytes()) {
        return Err(Bad::Broken);
    }
    serde_json::from_str(body).map_err(|_| Bad::Broken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Progress;
    use alloc::vec;

    #[test]
    fn round_trip_with_real_progress() {
        let mut v = Progress::default();
        v.xp = 42;
        v.challenges_done.insert((3, 1));
        v.trends.insert(crate::Club::Driver, vec![]);
        let text = pack(&v).unwrap();
        assert_eq!(unpack::<Progress>(&text), Ok(v));
        assert_eq!(unpack::<Progress>(&text[..text.len() / 2]), Err(Bad::Broken));
        assert_eq!(unpack::<Progress>("fairwhirl 99 0\n{}\n"), Err(Bad::Newer(99)));
    }
}
