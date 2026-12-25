// SPDX-License-Identifier: Apache-2.0
//! Finds what makes a frame late: `--pace` logs every frame over 25 ms with
//! the work that was done in it.

use bevy::{
    core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d},
    diagnostic::DiagnosticsStore,
    pbr::Shadow,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::RenderDiagnosticsPlugin,
        render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases},
    },
};
use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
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

/// Things handed to the graphics card one by one: solid, with holes, clear, and in shadows.
static DRAWS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

/// More than this in a frame is too much for the processor of a phone. Counted with `--split`.
const MOST: usize = 260;

fn draws(
    solid: Res<ViewBinnedRenderPhases<Opaque3d>>,
    holes: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    clear: Res<ViewSortedRenderPhases<Transparent3d>>,
    shade: Res<ViewBinnedRenderPhases<Shadow>>,
) {
    fn count<T: BinnedPhaseItem>(all: &ViewBinnedRenderPhases<T>) -> usize {
        all.values().map(|p| p.multidrawable_meshes.len() + p.batchable_meshes.len() + p.unbatchable_meshes.len()).sum()
    }
    let clear = clear.values().map(|p| p.items.len()).sum();
    DRAWS.iter().zip([count(&solid), count(&holes), clear, count(&shade)]).for_each(|(d, n)| d.store(n, Ordering::Relaxed));
}

/// What the graphics card and the processor spent on each step of a frame.
pub fn costs(store: &DiagnosticsStore) {
    let d = [0, 1, 2, 3].map(|i| DRAWS[i].load(Ordering::Relaxed));
    let all: usize = d.iter().sum();
    info!("{all} draws: solid {}, with holes {}, clear {}, shadows {}", d[0], d[1], d[2], d[3]);
    if crate::bundle::phone() && all > MOST {
        warn!("more than {MOST} draws are too many for a phone");
    }
    let mut all: Vec<_> = store
        .iter()
        .filter(|d| d.measurement().is_some_and(|m| m.time.elapsed().as_secs_f32() < 1.0))
        .filter_map(|d| Some((d.average()?, d.path().to_string())))
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let work = |n: &str| ["elapsed_gpu", "elapsed_cpu", "count"].iter().any(|k| n.ends_with(k));
    all.iter().filter(|d| d.0 > 0.05 && work(&d.1)).take(26).for_each(|(v, n)| info!("{v:8.2} {n}"));
    let size = |n: &str| ["fragment_shader_invocations", "vertex_shader_invocations"].iter().any(|k| n.ends_with(k));
    all.iter().filter(|d| d.0 > 2000.0 && size(&d.1)).take(16).for_each(|(v, n)| info!("{:8.0} thousand {n}", v / 1000.0));
}

/// Processor time of every kind of thread so far, in milliseconds.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn threads() -> BTreeMap<String, f32> {
    let mut out = BTreeMap::new();
    for t in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
        let Ok(s) = std::fs::read_to_string(t.path().join("stat")) else { continue };
        let (Some(a), Some(b)) = (s.find('('), s.rfind(')')) else { continue };
        let name = s[a + 1..b].trim_end_matches(|c: char| c.is_ascii_digit() || " ()".contains(c)).to_string();
        let v: Vec<f32> = s[b + 2..].split(' ').skip(11).take(2).filter_map(|v| v.parse().ok()).collect();
        // The clock of the kernel ticks a hundred times a second.
        *out.entry(name).or_default() += v.iter().sum::<f32>() * 10.0;
    }
    out
}
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn threads() -> BTreeMap<String, f32> {
    BTreeMap::new()
}

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        ON.store(true, Ordering::Relaxed);
        let born = Instant::now();
        let (mut last, mut told) = (born, born);
        let mut all: Vec<f32> = vec![];
        let mut before = threads();
        // On a phone every frame may take this long.
        let late = if crate::bundle::phone() { 50.0 } else { 25.0 };
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, draws.in_set(RenderSystems::PrepareBindGroups));
        }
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
                    let now = threads();
                    let mut busy: Vec<_> = now
                        .iter()
                        .map(|(n, t)| ((t - before.get(n).unwrap_or(&0.0)) / all.len() as f32, n))
                        .filter(|b| b.0 > 0.1)
                        .collect();
                    busy.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let list: Vec<_> = busy.iter().map(|(t, n)| format!("{n} {t:.1}")).collect();
                    info!("processor time in a frame: {}", list.join(", "));
                    before = now;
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
