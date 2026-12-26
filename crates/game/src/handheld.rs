// SPDX-License-Identifier: Apache-2.0
//! Handheld mode, for small computers held in the hand: 1280x720, at most thirty frames a second
//! at an even pace, the simplest picture and as little memory as a phone. `--handheld` turns it on
//! for once, the setting from the next start on.

use crate::{quality::Tier, store, studio::Args};
use std::sync::OnceLock;

/// Frames a second.
pub const MOST: f32 = 30.0;
pub const SIZE: (u32, u32) = (1280, 720);

static ON: OnceLock<bool> = OnceLock::new();

pub fn on() -> bool {
    ON.get().is_some_and(|o| *o)
}

/// Before anything is read, because the pictures depend on it. The settings of the player stay as
/// they are, only this run goes by other ones.
pub fn begin(args: &mut Args) {
    let on = args.handheld || (args.demo.is_none() && store::handheld());
    let on = *ON.get_or_init(|| on && !cfg!(any(target_os = "android", target_os = "ios")));
    if on {
        args.tier.get_or_insert(Tier::Lowest);
        if args.handheld {
            args.windowed.get_or_insert(true);
        }
    }
}
