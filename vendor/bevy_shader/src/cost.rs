// SPDX-License-Identifier: MIT OR Apache-2.0
//! What preparing shaders has cost since the program began.

use core::{
    fmt,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use std::time::Instant;

/// Pieces of one kind of work and the microseconds that threads spent on them.
#[derive(Default)]
pub struct Cost {
    count: AtomicU64,
    all: AtomicU64,
    most: AtomicU64,
}

impl Cost {
    const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            all: AtomicU64::new(0),
            most: AtomicU64::new(0),
        }
    }

    /// Does the work and counts it.
    pub fn count<T>(&self, work: impl FnOnce() -> T) -> T {
        let from = Instant::now();
        let done = work();
        let took = from.elapsed().as_micros() as u64;
        self.count.fetch_add(1, Relaxed);
        self.all.fetch_add(took, Relaxed);
        self.most.fetch_max(took, Relaxed);
        done
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = |us: &AtomicU64| us.load(Relaxed) as f64 / 1e6;
        write!(
            f,
            "{} in {:.2} s (longest {:.2})",
            self.count.load(Relaxed),
            s(&self.all),
            s(&self.most)
        )
    }
}

/// Sources composed out of their parts.
pub static COMPOSED: Cost = Cost::new();
/// Composed sources read from the folder instead.
pub static KEPT: Cost = Cost::new();
/// Sources read and checked by the renderer.
pub static MODULES: Cost = Cost::new();
/// Pipelines made by the renderer and the driver.
pub static PIPELINES: Cost = Cost::new();

/// Stages that came finished with the program instead.
pub static FINISHED: Cost = Cost::new();

/// All of it in one line.
pub fn told() -> String {
    alloc::format!("finished {FINISHED}, composed {COMPOSED}, kept {KEPT}, modules {MODULES}, pipelines {PIPELINES}")
}
