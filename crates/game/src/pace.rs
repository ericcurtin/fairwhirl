// SPDX-License-Identifier: Apache-2.0
//! Finds what makes a frame late: `--pace` logs every frame over 25 ms with
//! the work that was done in it.

use bevy::prelude::*;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

static ON: AtomicBool = AtomicBool::new(false);
static WORK: Mutex<Vec<(&str, f32)>> = Mutex::new(Vec::new());

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Notes the time from here to the end of the block.
pub struct Took(&'static str, Instant);

pub fn took(name: &'static str) -> Took {
    Took(name, Instant::now())
}

impl Drop for Took {
    fn drop(&mut self) {
        if ON.load(Ordering::Relaxed)
            && let Ok(mut w) = WORK.lock()
        {
            w.push((self.0, self.1.elapsed().as_secs_f32() * 1000.0));
        }
    }
}

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        ON.store(true, Ordering::Relaxed);
        let born = Instant::now();
        let mut last = born;
        app.add_systems(Last, move |screen: Res<State<crate::app::Screen>>, pipes: Res<crate::pipes::Pipes>| {
            let now = Instant::now();
            let ms = (now - last).as_secs_f32() * 1000.0;
            last = now;
            let mut work = WORK.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
            if ms > 25.0 {
                work.retain(|w| w.1 > 2.0);
                let list: Vec<_> = work.iter().map(|(n, t)| format!("{n} {t:.0}")).collect();
                let at = (now - born).as_secs_f32();
                info!("{at:6.2} s {:?}: {ms:.0} ms, {} shaders waiting, {}", screen.get(), pipes.waiting(), list.join(", "));
            }
        });
    }
}
