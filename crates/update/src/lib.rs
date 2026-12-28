// SPDX-License-Identifier: Apache-2.0
//! Newer versions of the game: [`look`](Updater::look) asks for the list of the newest release,
//! [`load`](Updater::load) fetches what is missing and puts the new version beside the old one,
//! [`home`] changes over at a start or an end and goes back if the new one fails.
//!
//! Every release has `update.txt`, signed with our own key. It names one list for each package.
//! A list says of which pieces the files are made and where the pieces are, often in an older
//! release. Everything is checked against it before it is used.

mod control;
pub mod courses;
mod cut;
mod fetch;
pub mod home;
mod keys;
mod list;
#[cfg(feature = "make")]
pub mod make;
mod patch;
mod sum;
mod system;
mod web;

pub use control::Control;
pub use fetch::{News, Updater, Want, keep};
pub use home::{Begin, Home};
pub use keys::{KEYS, known};
pub use list::{Block, FORM, File, Head, List, Named, PIECES, Patch, RELEASES, Version, signed};
pub use sum::Sum;
pub use system::humble;
pub use web::Web;

use std::{fmt, io, path::PathBuf};

/// Why there is no update now.
#[derive(Debug)]
pub enum Fault {
    /// Nothing came, or not all of it. Later perhaps.
    Net(String),
    /// Something is not what the signed list says.
    Bad(String),
    /// The disk is full. This many bytes are needed.
    Room(u64),
    /// The game may not write there.
    Place(PathBuf),
    Disk(io::Error),
    /// Another copy of the game is at it.
    Busy,
    Stopped,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Net(s) => write!(f, "no connection: {s}"),
            Self::Bad(s) => write!(f, "refused: {s}"),
            Self::Room(b) => write!(f, "not enough room, {} MB needed", b.div_ceil(1_000_000)),
            Self::Place(p) => write!(f, "cannot write to {}", p.display()),
            Self::Disk(e) => write!(f, "disk: {e}"),
            Self::Busy => f.write_str("another copy of the game is loading"),
            Self::Stopped => f.write_str("stopped"),
        }
    }
}

impl std::error::Error for Fault {}

impl From<io::Error> for Fault {
    fn from(e: io::Error) -> Self {
        if matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) { Self::Room(0) } else { Self::Disk(e) }
    }
}

pub type Result<T = ()> = std::result::Result<T, Fault>;
