// SPDX-License-Identifier: Apache-2.0
use crate::{Fault, Result};
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    thread,
    time::Duration,
};

/// Between the game and the thread that works for it.
#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    /// Waits while this is set.
    pub hold: AtomicBool,
    /// Bytes fetched, and to fetch.
    pub done: AtomicU64,
    pub all: AtomicU64,
}

impl Control {
    /// How much is done, in percent.
    pub fn share(&self) -> u64 {
        let all = self.all.load(Relaxed);
        self.done.load(Relaxed).min(all) * 100 / all.max(1)
    }

    /// Called often. Waits or ends the work if the game wants it. Whether it has waited.
    pub fn step(&self) -> Result<bool> {
        let mut waited = false;
        while self.hold.load(Relaxed) && !self.stop.load(Relaxed) {
            waited = true;
            thread::sleep(Duration::from_millis(100));
        }
        if self.stop.load(Relaxed) { Err(Fault::Stopped) } else { Ok(waited) }
    }

    /// Waits this long, but not when the game is left.
    pub fn sleep(&self, time: Duration) -> Result {
        for _ in 0..time.as_millis().div_ceil(100) {
            self.step()?;
            thread::sleep(Duration::from_millis(100));
        }
        self.step().map(|_| ())
    }
}
