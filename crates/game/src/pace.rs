// SPDX-License-Identifier: Apache-2.0
//! Finds what makes a frame late: `--pace` logs every frame over 25 ms with
//! the work that was done in it.

use crate::{
    app::Screen,
    beat,
    even::Even,
    memory,
    pipes::Pipes,
    world::{Loaded, Order},
};
use bevy::{
    app::MainScheduleOrder,
    core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d},
    diagnostic::{Diagnostic, DiagnosticsStore},
    ecs::schedule::ScheduleLabel,
    pbr::Shadow,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::RenderDiagnosticsPlugin,
        render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::WgpuFeatures,
        renderer::RenderDevice,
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

/// The time between two steps of a frame.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct Mark(&'static str);

/// Notes how long the main steps of the game took.
fn mark(app: &mut App, after: impl ScheduleLabel, name: &'static str) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    app.init_schedule(Mark(name)).add_systems(Mark(name), move || {
        let (Ok(mut last), Ok(mut w)) = (LAST.lock(), WORK.lock()) else { return };
        if let Some(t) = last.replace(Instant::now()).filter(|_| name != "between") {
            w.push((name, t.elapsed().as_secs_f32() * 1000.0));
        }
    });
    app.world_mut().resource_mut::<MainScheduleOrder>().insert_after(after, Mark(name));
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
    // See `sky::shadow`: it should never be empty.
    #[cfg(feature = "steps")]
    {
        static SHADE: AtomicUsize = AtomicUsize::new(usize::MAX);
        let n = count(&shade);
        let was = SHADE.swap(n, Ordering::Relaxed);
        if (was == 0) != (n == 0) {
            info!("shadow pass {}: {n} draws", if n == 0 { "goes" } else { "comes" });
        }
    }
    DRAWS.iter().zip([count(&solid), count(&holes), clear, count(&shade)]).for_each(|(d, n)| d.store(n, Ordering::Relaxed));
}

/// What the graphics card and the processor spent on each step of a frame.
pub fn costs(store: &DiagnosticsStore) {
    let d = [0, 1, 2, 3].map(|i| DRAWS[i].load(Ordering::Relaxed));
    let all: usize = d.iter().sum();
    info!("{all} draws: solid {}, with holes {}, clear {}, shadows {}", d[0], d[1], d[2], d[3]);
    if crate::bundle::lean() && all > MOST {
        warn!("more than {MOST} draws are too many for a phone");
    }
    let mut all: Vec<_> = store.iter().filter_map(|d| Some((lately(d, 60)?, d.path().to_string()))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let work = |n: &str| ["elapsed_gpu", "elapsed_cpu", "count"].iter().any(|k| n.ends_with(k));
    all.iter().filter(|d| d.0 > 0.05 && work(&d.1)).take(26).for_each(|(v, n)| info!("{v:8.2} {n}"));
    let size = |n: &str| ["fragment_shader_invocations", "vertex_shader_invocations"].iter().any(|k| n.ends_with(k));
    all.iter().filter(|d| d.0 > 1000.0 && size(&d.1)).take(16).for_each(|(v, n)| info!("{:8.0} thousand {n}", v / 1000.0));
}

/// What the next line about the frames since the last one is called, from the script word `sum`.
pub static CALLED: Mutex<Option<String>> = Mutex::new(None);

/// How long the pictures stayed on the screen itself, in milliseconds, and the length of its beat.
/// Only the screen knows that: the clock of the game called a picture even that was not.
struct Stayed(Vec<f32>, f32);

impl Stayed {
    /// How many stayed for how many beats, and the last ones in order.
    fn say(&self) -> String {
        let beats: Vec<_> = self.0.iter().map(|g| (g / self.1.max(1.0)).round() as u32).collect();
        let mut count = BTreeMap::<u32, usize>::new();
        beats.iter().for_each(|b| *count.entry(*b).or_default() += 1);
        let count: Vec<_> = count.iter().map(|(b, n)| format!("{n} for {b}")).collect();
        let last = beats[beats.len().saturating_sub(60)..].iter().map(|b| char::from_digit(*b, 36).unwrap_or('+'));
        format!("as shown, beats of {:.2} ms: {}; the last {}", self.1, count.join(", "), last.collect::<String>())
    }
}

/// The numbers that matter on a small computer, in one line. `all` are the times of the frames, sorted.
fn sum_up(
    name: &str,
    all: &[f32],
    shown: &mut Stayed,
    work: &[[f32; 3]],
    busy: f32,
    store: &DiagnosticsStore,
    card: Option<&RenderDevice>,
) {
    if all.is_empty() {
        return;
    }
    let by = if shown.0.is_empty() { "by the clock of the game, NOT as shown".into() } else { shown.say() };
    shown.0.sort_by(f32::total_cmp);
    let all = if shown.0.is_empty() { all } else { &shown.0 };
    let at = |k: f32| all[((all.len() - 1) as f32 * k) as usize];
    let count = |what: &str| -> f64 {
        store.iter().filter(|d| d.path().as_str().ends_with(what)).filter_map(|d| lately(d, all.len())).sum()
    };
    let mb = |b: u64| b as f64 / 1e6;
    let (own, most) = memory::own().unwrap_or_default();
    let graphics = card.and_then(|c| c.wgpu_device().generate_allocator_report()).map_or(0, |r| r.total_reserved_bytes);
    let [game, draw, picture] = beat::parts();
    let [most_game, most_draw, most_picture] = [0, 1, 2].map(|i| {
        let mut v: Vec<_> = work.iter().map(|w| w[i]).collect();
        v.sort_by(f32::total_cmp);
        v.get((v.len() * 99 / 100).min(v.len().saturating_sub(1))).copied().unwrap_or_default()
    });
    info!(
        "sum{name}: frame {:.1} ms, one in twenty over {:.1}; processor {busy:.1} ms (game {game:.1}, drawing {draw:.1}), graphics {picture:.1} ms; \
         one in a hundred of them {most_game:.1}, {most_draw:.1}, {most_picture:.1}; {} draws, {:.0} thousand triangles, {:.0} thousand corners, {:.2} million pixels; program {:.0} MB (at most {:.0}), graphics {:.0} MB; \
         {:.1} frames a second, one in a hundred over {:.0} ms, longest {:.0}; {by}",
        at(0.5),
        at(0.95),
        DRAWS.iter().map(|d| d.load(Ordering::Relaxed)).sum::<usize>(),
        count("clipper_invocations") / 1e3,
        count("vertex_shader_invocations") / 1e3,
        count("fragment_shader_invocations") / 1e6,
        mb(own),
        mb(most),
        mb(graphics),
        1000.0 * all.len() as f32 / all.iter().sum::<f32>(),
        at(0.99),
        at(1.0),
    );
}

/// The usual value in the last frames, if it was measured there.
fn lately(d: &Diagnostic, frames: usize) -> Option<f64> {
    d.measurement().filter(|m| m.time.elapsed().as_secs_f32() < 1.0)?;
    let all: Vec<f64> = d.values().copied().collect();
    let mut v = all[all.len().saturating_sub(frames.max(8))..].to_vec();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Processor time in a frame by kind of thread, longest first, since `before`.
fn busy(before: &BTreeMap<String, f32>, frames: usize) -> Vec<(f32, String)> {
    let part = |(n, t): (String, f32)| ((t - before.get(&n).unwrap_or(&0.0)) / frames.max(1) as f32, n);
    let mut all: Vec<_> = threads().into_iter().map(part).filter(|b| b.0 > 0.1).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all
}

fn say(busy: &[(f32, String)]) {
    let list: Vec<_> = busy.iter().map(|(t, n)| format!("{n} {t:.1}")).collect();
    info!("processor time in a frame: {}", list.join(", "));
}

/// What the graphics card of this device can do for the numbers here.
fn skills(card: Option<Res<RenderDevice>>) {
    use WgpuFeatures as F;
    let Some(card) = card else { return };
    let f = card.features();
    let has = |n: &str, what: F| format!("{n} {}", if f.contains(what) { "yes" } else { "no" });
    info!(
        "{}, {}, {}, {}, {}",
        has("times", F::TIMESTAMP_QUERY),
        has("times between passes", F::TIMESTAMP_QUERY_INSIDE_ENCODERS),
        has("times within passes", F::TIMESTAMP_QUERY_INSIDE_PASSES),
        has("counts", F::PIPELINE_STATISTICS_QUERY),
        has("many materials at once", F::PARTIALLY_BOUND_BINDING_ARRAY),
    );
}

/// How long it takes from the start to the title, and from the wish for a hole until it is in view.
fn waits(
    screen: Res<State<Screen>>,
    order: Option<Res<Order>>,
    loaded: Option<Res<Loaded>>,
    pipes: Res<Pipes>,
    time: Res<Time<Real>>,
    mut asked: Local<Option<Instant>>,
    mut titled: Local<bool>,
) {
    if !*titled && *screen.get() != Screen::Loading {
        *titled = true;
        info!("wait: title after {:.1} s", time.elapsed_secs());
    }
    let Some(o) = order else { return };
    if o.is_changed() {
        asked.get_or_insert_with(Instant::now);
    }
    if pipes.waiting() == 0
        && loaded.is_some_and(|l| l.order == *o)
        && let Some(t) = asked.take()
    {
        info!("wait: hole {} after {:.1} s", o.hole + 1, t.elapsed().as_secs_f32());
    }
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
        let (mut part, mut then): (Vec<f32>, _) = (vec![], threads());
        let [mut loads, mut ten_loads] = [(); 2].map(|_| Vec::<[f32; 3]>::new());
        let [mut own, mut ten] = [(); 2].map(|_| Stayed(vec![], 0.0));
        // On a phone every frame may take this long.
        let late = if crate::bundle::lean() { 40.0 } else { 25.0 };
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, draws.in_set(RenderSystems::PrepareBindGroups));
            #[cfg(feature = "steps")]
            r.add_systems(Render, (|| crate::steps::picture(true)).in_set(RenderSystems::PostCleanup));
        }
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        mark(app, First, "between");
        mark(app, PreUpdate, "before");
        mark(app, Update, "update");
        mark(app, SpawnScene, "scenes");
        mark(app, PostUpdate, "after");
        app.add_systems(Last, waits).add_systems(Startup, skills);
        app.add_systems(
            Last,
            (move |screen: Res<State<Screen>>,
                  pipes: Res<Pipes>,
                  store: Res<DiagnosticsStore>,
                  card: Option<Res<RenderDevice>>,
                  even: Res<Even>| {
                let now = Instant::now();
                let (gaps, beat) = even.gaps();
                for s in [&mut own, &mut ten] {
                    s.0.extend(&gaps);
                    s.1 = beat;
                }
                let ms = (now - last).as_secs_f32() * 1000.0;
                #[cfg(feature = "steps")]
                {
                    crate::steps::picture(false);
                    if let Some(l) = crate::steps::large(last) {
                        info!("large step at {:.2} s, {:?}: {l}", (now - born).as_secs_f32(), screen.get());
                    }
                }
                last = now;
                part.push(ms);
                loads.push(beat::parts());
                ten_loads.push(beat::parts());
                if let Some(name) = CALLED.lock().ok().and_then(|mut c| c.take()) {
                    part.sort_by(f32::total_cmp);
                    let busy = busy(&then, part.len());
                    if name != "-" {
                        sum_up(&format!(" {name}"), &part, &mut own, &loads, busy.iter().map(|b| b.0).sum(), &store, card.as_deref());
                        say(&busy);
                        costs(&store);
                    }
                    #[cfg(feature = "steps")]
                    crate::steps::heaviest(if name == "-" { 0 } else { 24 }).iter().for_each(|l| info!("heavy in {name}: {l}"));
                    then = threads();
                    part.clear();
                    loads.clear();
                    own.0.clear();
                }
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
                    let busy = busy(&before, all.len());
                    say(&busy);
                    before = threads();
                    sum_up("", &all, &mut ten, &ten_loads, busy.iter().map(|b| b.0).sum(), &store, card.as_deref());
                    costs(&store);
                    all.clear();
                    ten_loads.clear();
                    ten.0.clear();
                }
                if ms > late {
                    work.retain(|w| w.1 > 4.0);
                    let list: Vec<_> = work.iter().map(|(n, t)| format!("{n} {t:.0}")).collect();
                    let at = (now - born).as_secs_f32();
                    let [game, draw, picture] = beat::parts();
                    let [spare, slept] = crate::display::rested();
                    info!(
                        "{at:6.2} s {:?}: {ms:.0} ms (game {game:.0}, drawing {draw:.0}, waiting {:.0}, graphics {picture:.0}; {spare:.0} left, slept {slept:.0}), \
                         {} shaders waiting, {}",
                        screen.get(),
                        beat::waited(),
                        pipes.waiting(),
                        list.join(", ")
                    );
                    // The picture before may be drawn at the same time.
                    #[cfg(feature = "steps")]
                    if let Some(l) = crate::steps::told(now - std::time::Duration::from_secs_f32(ms / 1000.0 + 0.02), 0.8, 14) {
                        info!("steps {at:6.2} s: {l}");
                    }
                }
            })
            .after(beat::Waits),
        );
    }
}
