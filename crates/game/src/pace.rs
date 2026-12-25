// SPDX-License-Identifier: Apache-2.0
//! Finds what makes a frame late: `--pace` logs every frame over 25 ms with
//! the work that was done in it.

use bevy::{diagnostic::DiagnosticsStore, prelude::*, render::diagnostic::RenderDiagnosticsPlugin};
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

/// What the graphics card and the processor spent on each step of a frame.
pub fn costs(store: &DiagnosticsStore) {
    let mut all: Vec<_> = store
        .iter()
        .filter(|d| d.measurement().is_some_and(|m| m.time.elapsed().as_secs_f32() < 1.0))
        .filter_map(|d| Some((d.average()?, d.path().to_string())))
        .filter(|d| d.0 > 0.15 && (d.1.ends_with("elapsed_gpu") || d.1.ends_with("elapsed_cpu") || d.1.contains("count")))
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.iter().take(26).for_each(|(v, n)| info!("{v:8.2} {n}"));
}

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        ON.store(true, Ordering::Relaxed);
        let born = Instant::now();
        let (mut last, mut told) = (born, born);
        let mut all: Vec<f32> = vec![];
        // On a phone every frame may take this long.
        let late = if crate::bundle::phone() { 50.0 } else { 25.0 };
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        app.add_systems(
            Last,
            move |screen: Res<State<crate::app::Screen>>, pipes: Res<crate::pipes::Pipes>, store: Res<DiagnosticsStore>| {
                let now = Instant::now();
                let ms = (now - last).as_secs_f32() * 1000.0;
                last = now;
                let mut work = WORK.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
                all.push(ms);
                if (now - told).as_secs() >= 10 {
                    told = now;
                    all.sort_by(f32::total_cmp);
                    let at = |k: f32| all[((all.len() - 1) as f32 * k) as usize];
                    info!(
                        "{:?}: {:.0} ms a frame, one in twenty over {:.0}, {} frames in 10 s",
                        screen.get(),
                        at(0.5),
                        at(0.95),
                        all.len()
                    );
                    costs(&store);
                    all.clear();
                }
                if ms > late {
                    work.retain(|w| w.1 > 2.0);
                    let list: Vec<_> = work.iter().map(|(n, t)| format!("{n} {t:.0}")).collect();
                    let at = (now - born).as_secs_f32();
                    info!("{at:6.2} s {:?}: {ms:.0} ms, {} shaders waiting, {}", screen.get(), pipes.waiting(), list.join(", "));
                }
            },
        );
    }
}
