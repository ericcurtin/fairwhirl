// SPDX-License-Identifier: Apache-2.0
//! The game and the beat of the screen: when the next picture of the window is asked for, how
//! long that takes, and how much work a frame is without the waiting.

use crate::{app::Profile, display::median, even::Even, handheld, pipes::Pipes, studio::Args};
use bevy::{
    prelude::*,
    render::{
        MainWorld, Render, RenderApp, RenderSystems,
        camera::SortedCameras,
        render_resource::{Buffer, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, MapMode, WgpuFeatures},
        renderer::{RenderAdapterInfo, RenderDevice, RenderGraph, RenderGraphSystems, RenderInstance, RenderQueue},
        sync_world::MainEntity,
        view::window::{ExtractedWindow, SurfaceData, create_surfaces, prepare_windows},
    },
    window::{Monitor, OnMonitor, PresentMode, PrimaryMonitor, PrimaryWindow},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use wgpu::{QuerySet, QuerySetDescriptor, QueryType};

/// Microseconds of the last frame.
static WAIT: AtomicU32 = AtomicU32::new(0);
/// From the picture of the window to its return.
static HELD: AtomicU32 = AtomicU32::new(0);
static DRAW: AtomicU32 = AtomicU32::new(0);
static CARD: AtomicU32 = AtomicU32::new(0);
static PLAY: AtomicU32 = AtomicU32::new(0);

fn since(t: Option<Instant>) -> u32 {
    t.map_or(0, |t| t.elapsed().as_micros() as u32)
}

/// Seconds of work in a frame: the longest of game, drawing and graphics card, which work side
/// by side. `None` where the card cannot tell its time.
pub fn work() -> Option<f32> {
    let card = CARD.load(Relaxed);
    (card > 0).then(|| card.max(DRAW.load(Relaxed)).max(PLAY.load(Relaxed)) as f32 / 1e6)
}

/// Milliseconds of game, drawing and graphics card in the last frame.
pub fn parts() -> [f32; 3] {
    [&PLAY, &DRAW, &CARD].map(|v| v.load(Relaxed) as f32 / 1000.0)
}

/// Milliseconds the last frame waited for the picture of the window.
pub fn waited() -> f32 {
    WAIT.load(Relaxed) as f32 / 1000.0
}

/// Is a frame too much for this computer? `every` is the time from one to the next, `hz` the
/// screen if the game waits for it. Late frames alone do not count: only a computer that also
/// has too much work gets a simpler picture.
pub fn slow(every: f32, work: Option<f32>, hz: Option<f32>, limit: f32) -> bool {
    // Pictures come at whole beats: as many of them as fit, but at least one.
    let beat = hz.filter(|h| *h > 1.0).map(|h| 1.0 / h);
    let due = beat.map_or(limit, |b| b * (limit / b).floor().max(1.0));
    let late = if beat.is_some() { due * 1.1 } else { due };
    every > late && work.is_none_or(|w| w > due * 0.85)
}

/// Every other beat is missed and it is not for the work: the driver or the system holds the
/// pictures back. Seen on a laptop whose NVIDIA card draws for a screen on the Intel chip.
fn held_back(every: f32, work: Option<f32>, hz: f32) -> bool {
    every * hz > 1.8 && work.is_some_and(|w| w * hz < 0.7)
}

/// The screen the window is on, and how pictures get there.
#[derive(Resource, Default)]
pub struct Beat {
    /// Pictures a second.
    pub hz: Option<f32>,
    way: Way,
    times: Vec<f32>,
    work: Vec<f32>,
}

/// The driver keeps the beat. If that costs every other picture, the game keeps it by its own
/// clock and the newest picture is shown. If that is no better, the driver has it for good.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Way {
    #[default]
    Driver,
    Trial,
    Clock,
    Given,
}

impl Beat {
    /// The beat a frame has to wait for, if it waits.
    pub fn kept(&self, vsync: bool) -> Option<f32> {
        self.hz.filter(|_| vsync)
    }
}

pub struct BeatPlugin;

impl Plugin for BeatPlugin {
    fn build(&self, app: &mut App) {
        let Some(args) = app.world().get_resource::<Args>().cloned() else { return };
        // Phones keep to a pace of their own, and only the times are of interest. Not tried on iPhones.
        let phone = cfg!(any(target_os = "android", target_os = "ios"));
        if args.headless || (cfg!(target_os = "ios") && !args.pace) {
            return;
        }
        app.init_resource::<Beat>()
            .add_systems(First, |mut t: ResMut<Started>| t.0 = Some(Instant::now()))
            .add_systems(PostUpdate, screen)
            .add_systems(Last, (|t: Res<Started>| PLAY.store(since(t.0), Relaxed)).before(Waits))
            .init_resource::<Started>();
        if !phone {
            app.add_systems(PostUpdate, (watch, force).chain().after(screen)).add_systems(Last, keep.in_set(Waits));
        }
        if args.pace {
            app.add_systems(Last, tell);
        }
        let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
        r.init_resource::<Turn>()
            .add_systems(ExtractSchedule, |_: Res<MainWorld>, mut t: ResMut<Turn>| (t.start, t.wait) = (Some(Instant::now()), 0))
            .add_systems(Render, acquire.after(create_surfaces).before(prepare_windows))
            .add_systems(Render, returned.after(RenderSystems::Render).in_set(RenderSystems::Cleanup));
        r.add_systems(RenderGraph, drawn.in_set(RenderGraphSystems::Finish).after(clock_off));
        r.add_systems(RenderGraph, (clock_on.in_set(RenderGraphSystems::Begin), clock_off.in_set(RenderGraphSystems::Finish)));
    }
}

/// Systems that hold a frame back until it is due.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Waits;

#[derive(Resource, Default)]
struct Started(Option<Instant>);

/// Times of the frame being drawn.
#[derive(Resource, Default)]
struct Turn {
    start: Option<Instant>,
    got: Option<Instant>,
    /// All is sent to the graphics card.
    drawn: Option<Instant>,
    wait: u32,
}

/// Asks for the picture of the window. The engine's own system then finds that it is there.
fn acquire(
    windows: Query<(MainEntity, &mut ExtractedWindow, Option<&SurfaceData>)>,
    device: Res<RenderDevice>,
    cameras: Res<SortedCameras>,
    instance: Res<RenderInstance>,
    mut turn: ResMut<Turn>,
) {
    // After a change of size the engine asks by itself, and nobody may ask twice.
    if windows.iter().any(|(_, w, _)| w.size_changed || w.present_mode_changed) {
        return;
    }
    let t = Instant::now();
    #[cfg(target_os = "linux")]
    prepare_windows(windows, device, cameras, instance);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = instance;
        prepare_windows(windows, device, cameras);
    }
    (turn.wait, turn.got) = (since(Some(t)), Some(Instant::now()));
}

fn drawn(mut turn: ResMut<Turn>) {
    turn.drawn = Some(Instant::now());
}

/// Some drivers wait when they are asked for a picture, others when they get it back.
fn returned(turn: Res<Turn>, even: Res<Even>) {
    even.handed_over();
    let wait = turn.wait + since(turn.drawn);
    WAIT.store(wait, Relaxed);
    HELD.store(since(turn.got), Relaxed);
    DRAW.store(since(turn.start).saturating_sub(wait), Relaxed);
}

fn screen(
    windows: Query<Option<&OnMonitor>, With<PrimaryWindow>>,
    first: Query<&Monitor, With<PrimaryMonitor>>,
    all: Query<&Monitor>,
    mut b: ResMut<Beat>,
) {
    let on = windows.single().ok().flatten().and_then(|o| all.get(o.0).ok());
    let m = on.or(first.single().ok()).or(all.iter().next());
    b.hz = m.and_then(|m| m.refresh_rate_millihertz).map(|r| r as f32 / 1000.0);
}

/// Looks every two seconds whether the driver keeps the beat of the screen.
fn watch(
    args: Res<Args>,
    me: Res<Profile>,
    pipes: Res<Pipes>,
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut b: ResMut<Beat>,
) {
    let b = &mut *b;
    let (Some(hz), None, true) = (b.hz, args.present, me.settings.vsync) else {
        (b.way, b.times, b.work) = default();
        return;
    };
    // Every second beat is missed on purpose in handheld mode.
    if matches!(b.way, Way::Clock | Way::Given) || handheld::on() {
        return;
    }
    // Behind other windows the engine and the system slow the game down on purpose.
    if pipes.waiting() > 0 || !windows.single().is_ok_and(|w| w.focused) {
        b.times.clear();
        b.work.clear();
        return;
    }
    b.times.push(time.delta_secs());
    b.work.extend(work());
    if b.times.iter().sum::<f32>() < 2.0 {
        return;
    }
    let every = median(&mut b.times);
    let work = (!b.work.is_empty()).then(|| median(&mut b.work));
    b.times.clear();
    b.work.clear();
    let back = held_back(every, work, hz);
    let way = match b.way {
        Way::Driver if back => Way::Trial,
        Way::Trial if every * hz < 1.3 => Way::Clock,
        Way::Trial => Way::Given,
        w => w,
    };
    if way != b.way {
        let (every, work) = (every * 1000.0, work.unwrap_or(0.0) * 1000.0);
        info!("{every:.1} ms a frame with {work:.1} ms of work on a screen of {hz:.0} Hz: from {:?} to {way:?}", b.way);
        b.way = way;
    }
}

/// `--present` stands above the setting.
fn force(args: Res<Args>, b: Res<Beat>, mut w: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut w) = w.single_mut() else { return };
    let own = match b.way {
        Way::Trial | Way::Clock => Some(PresentMode::Mailbox),
        Way::Given if w.present_mode == PresentMode::Mailbox => Some(PresentMode::AutoVsync),
        _ => None,
    };
    if let Some(p) = args.present.or(own)
        && w.present_mode != p
    {
        w.present_mode = p;
    }
}

/// Seconds from one frame to the next by the clock of the game, if it is the clock that counts.
/// `free` is a driver that does not wait, and `most` are the frames a second that are allowed.
fn step(hz: Option<f32>, free: bool, most: Option<f32>) -> Option<f32> {
    let hz = hz.filter(|h| *h > 1.0);
    match (hz, most) {
        // Whole beats of the screen, so that every picture stays for the same time.
        (Some(hz), Some(m)) => Some((hz / m - 0.05).ceil().max(1.0)).filter(|n| *n > 1.0 || free).map(|n| n / hz),
        (None, Some(m)) => Some(1.0 / m),
        (Some(hz), None) => free.then(|| 1.0 / hz.max(24.0)),
        _ => None,
    }
}

/// Without a driver that waits, the game would draw as many pictures as it can. In handheld mode
/// it draws every second one on most screens.
fn keep(b: Res<Beat>, even: Res<Even>, w: Query<&Window, With<PrimaryWindow>>, mut next: Local<Option<Instant>>) {
    let free = w.single().is_ok_and(|w| w.present_mode == PresentMode::Mailbox);
    if let Some(ms) = handheld::on().then(|| even.wait(handheld::MOST)).flatten() {
        std::thread::sleep(Duration::from_secs_f32(ms.max(0.0) / 1000.0));
        *next = Some(Instant::now() + Duration::from_secs_f32(1.0 / handheld::MOST));
        return;
    }
    let Some(step) = step(b.hz, free, handheld::on().then_some(handheld::MOST)) else { return };
    let (step, now) = (Duration::from_secs_f32(step), Instant::now());
    let due = next.filter(|t| *t + step > now && *t < now + step).unwrap_or(now);
    std::thread::sleep(due.saturating_duration_since(now));
    *next = Some(due + step);
}

/// A line every ten seconds.
fn tell(
    args: Res<Args>,
    b: Res<Beat>,
    me: Res<Profile>,
    card: Option<Res<RenderAdapterInfo>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<Instant>>,
    mut from: Local<Option<Instant>>,
    mut all: Local<[Vec<f32>; 6]>,
) {
    let every = since(last.replace(Instant::now()));
    let now = [every, WAIT.load(Relaxed), HELD.load(Relaxed), PLAY.load(Relaxed), DRAW.load(Relaxed), CARD.load(Relaxed)];
    all.iter_mut().zip(now).for_each(|(l, v)| l.push(v as f32 / 1000.0));
    let start = *from.get_or_insert_with(Instant::now);
    let (true, Ok(w)) = (start.elapsed().as_secs() >= 10, windows.single()) else { return };
    let n = all[0].len();
    let mean = all[1].iter().sum::<f32>() / n as f32;
    let [every, _, held, play, draw, graphics] = std::array::from_fn(|i| median(&mut all[i]));
    let (card, by) = card.map_or(default(), |c| (c.name.clone(), format!("{:?}", c.backend)));
    let size = w.physical_size();
    info!(
        "beat: {every:.1} ms a frame ({n}), waiting {mean:.1}, picture held {held:.1}; work: game {play:.1}, drawing {draw:.1}, \
         graphics {graphics:.1}; {:?} by {:?}, latency {}, vsync {}, threads {}, {by} {card}, screen {} Hz, {}x{} {:?}, {}",
        w.present_mode,
        b.way,
        w.desired_maximum_frame_latency.map_or(2, |l| l.get()),
        me.settings.vsync,
        if args.many { "many" } else { "one" },
        b.hz.map_or("unknown".into(), |h| format!("{h:.2}")),
        size.x,
        size.y,
        w.mode,
        if w.focused { "in front" } else { "NOT IN FRONT" },
    );
    (*from, *all) = (Some(Instant::now()), default());
}

/// Two time stamps around the work of the graphics card, in one frame of four.
#[derive(Default)]
struct Clock {
    set: Option<(QuerySet, Buffer, Buffer)>,
    count: u32,
    running: bool,
    /// 0 free, 1 on its way, 2 ready to read.
    state: Arc<AtomicU32>,
}

#[derive(Resource, Default)]
struct Card(Clock);

fn clock_on(mut commands: Commands, card: Option<ResMut<Card>>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let need = WgpuFeatures::TIMESTAMP_QUERY | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if !device.features().contains(need) {
        return;
    }
    let Some(mut card) = card else {
        commands.init_resource::<Card>();
        return;
    };
    let c = &mut card.0;
    let (set, _, read) = c.set.get_or_insert_with(|| {
        let d = device.wgpu_device();
        let buffer = |usage| d.create_buffer(&BufferDescriptor { label: None, size: 16, usage, mapped_at_creation: false });
        (
            d.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 2 }),
            buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC).into(),
            buffer(BufferUsages::COPY_DST | BufferUsages::MAP_READ).into(),
        )
    });
    if c.state.load(Relaxed) == 2 {
        if let Ok(v) = read.slice(..).get_mapped_range() {
            let at = |i: usize| v[i..i + 8].try_into().map_or(0, u64::from_le_bytes);
            let us = at(8).saturating_sub(at(0)) as f32 * queue.get_timestamp_period() / 1000.0;
            CARD.store(us as u32, Relaxed);
        }
        read.unmap();
        c.state.store(0, Relaxed);
    }
    c.count += 1;
    c.running = c.count % 4 == 0 && c.state.load(Relaxed) == 0;
    if c.running {
        let mut e = device.create_command_encoder(&CommandEncoderDescriptor::default());
        e.write_timestamp(set, 0);
        queue.submit([e.finish()]);
    }
}

fn clock_off(card: Option<ResMut<Card>>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let Some(card) = card.filter(|c| c.0.running) else { return };
    let Some((set, own, read)) = &card.0.set else { return };
    let mut e = device.create_command_encoder(&CommandEncoderDescriptor::default());
    e.write_timestamp(set, 1);
    e.resolve_query_set(set, 0..2, own, 0);
    e.copy_buffer_to_buffer(own, 0, read, 0, 16);
    queue.submit([e.finish()]);
    let state = card.0.state.clone();
    state.store(1, Relaxed);
    read.slice(..).map_async(MapMode::Read, move |r| state.store(if r.is_ok() { 2 } else { 0 }, Relaxed));
}

/// `--present`.
pub fn mode(name: &str) -> Option<PresentMode> {
    Some(match name {
        "auto" => PresentMode::AutoVsync,
        "fifo" => PresentMode::Fifo,
        "mailbox" => PresentMode::Mailbox,
        "immediate" => PresentMode::Immediate,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: f32 = 1.0 / 52.0;

    fn at(every: f32, work: f32, hz: f32) -> bool {
        slow(every / 1000.0, Some(work / 1000.0), Some(hz), LIMIT)
    }

    #[test]
    fn the_wait_for_the_screen_is_no_reason_for_a_simpler_picture() {
        // One beat a frame and little work, on every kind of screen.
        for hz in [30.0, 50.0, 59.94, 60.0, 75.0, 120.0, 144.0] {
            assert!(!at(1000.0 / hz, 5.0, hz), "{hz}");
        }
        // Every other beat is missed although there is hardly any work.
        for hz in [30.0, 50.0, 60.0, 75.0] {
            assert!(!at(2000.0 / hz, 6.0, hz), "{hz}");
        }
        // Two beats a frame are still sixty and more.
        assert!(!at(16.7, 12.0, 120.0) && !at(13.9, 12.0, 144.0));
    }

    #[test]
    fn handheld_frames_come_at_whole_beats() {
        let at = |hz, free| step(hz, free, Some(30.0)).map(|s| s * 1000.0);
        let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 0.05);
        for (hz, ms) in [(60.0, 33.33), (59.94, 33.37), (90.0, 33.33), (120.0, 33.33), (50.0, 40.0), (75.0, 40.0), (144.0, 34.72)]
        {
            assert!(near(at(Some(hz), false), ms) && near(at(Some(hz), true), ms), "{hz}");
        }
        // A screen that is slow enough keeps the time by itself.
        assert!(at(Some(30.0), false).is_none() && near(at(Some(30.0), true), 33.33) && near(at(None, false), 33.33));
        // Without the mode nothing changes.
        assert!(step(Some(60.0), false, None).is_none() && step(None, true, None).is_none());
        assert_eq!(step(Some(60.0), true, None), Some(1.0 / 60.0));
    }

    #[test]
    fn a_driver_that_misses_beats_is_found() {
        for hz in [30.0, 50.0, 60.0, 75.0, 120.0, 144.0] {
            assert!(held_back(2.0 / hz, Some(0.4 / hz), hz) && !held_back(1.0 / hz, Some(0.4 / hz), hz));
            // Too much work, or nobody knows how much: the driver is not to blame.
            assert!(!held_back(2.0 / hz, Some(1.2 / hz), hz) && !held_back(2.0 / hz, None, hz));
        }
    }

    #[test]
    fn too_much_work_is() {
        for (every, work, hz) in [(33.3, 18.0, 60.0), (40.0, 22.0, 50.0), (66.7, 36.0, 30.0)] {
            assert!(at(every, work, hz), "{hz}");
        }
        // Misses the beat by a little and falls to 37, 40 and 48 pictures.
        assert!(at(26.7, 15.0, 75.0) && at(25.0, 18.0, 120.0) && at(20.8, 15.0, 144.0));
        // Nobody waits for a screen, or nobody knows it.
        assert!(slow(0.025, Some(0.024), None, LIMIT) && !slow(0.017, Some(0.017), None, LIMIT));
        // The card cannot tell: then the frames have to do.
        assert!(slow(0.034, None, Some(60.0), LIMIT) && !slow(0.0168, None, Some(60.0), LIMIT));
    }
}
