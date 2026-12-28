// SPDX-License-Identifier: Apache-2.0
//! From the first frame to the title. The title only comes when its scene is built, every
//! shader for it is ready and the picture runs evenly, so nothing heavy happens in view.

use crate::{
    app::{Profile, Screen, Toast, ToastKind},
    beat::{self, Beat},
    camera::Eye,
    display, memory,
    people::Arriving,
    pipes::Pipes,
    quality::{Quality, SOFTWARE},
    splash,
    still::Change,
    studio::Args,
    ui::{self, Page, gallery::Gallery, kit::Theme},
    world::{Loaded, Missing, Order, Ready, Soon, kit::Kit, sky::Lit},
};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        mesh::RenderMesh,
        render_asset::{RenderAssetBytesPerFrame, RenderAssetBytesPerFrameLimiter, prepare_assets},
        renderer::RenderDevice,
        texture::GpuImage,
        view::ExtractedWindow,
    },
    ui::UiSystems,
};
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    /// Pictures and models are being read.
    #[default]
    Read,
    /// The hole is built.
    Build,
    /// The golfer of the first menu is drawn behind the loading picture.
    Golfer,
    /// The view of the title, too.
    View,
    /// How fast is this machine? Only on the first start.
    Measure,
    /// A few even frames, then the title.
    Settle,
}

#[derive(Resource, Default)]
pub struct Opening {
    pub act: Act,
    /// How much is done. Never goes back.
    share: f32,
    /// Seconds and quiet frames in this act.
    time: f32,
    quiet: u32,
    most: usize,
    times: Vec<f32>,
    work: Vec<f32>,
}

/// Real seconds since the program began, once it was asked for the first time.
pub fn since() -> f32 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Writes down when the start got this far.
pub fn mark(what: &str) {
    info!("{what}: {:.2} s", since());
}

impl Opening {
    fn turn(&mut self, act: Act, card: Option<&RenderDevice>) {
        let shaders = bevy::shader::cost::told();
        info!("{act:?} after {:?} took {:.1} s, {:.1} s since the start; shaders: {shaders}", self.act, self.time, since());
        memory::note(&format!("{act:?}"), card);
        (self.act, self.time, self.quiet, self.most) = (act, 0.0, 0, 0);
        self.times.clear();
        self.work.clear();
    }
}

pub struct OpeningPlugin;

impl Plugin for OpeningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Opening>()
            .insert_resource(RenderAssetBytesPerFrame::new(bytes(true)))
            .add_systems(PreStartup, || mark("systems of the start"))
            .add_systems(PostStartup, || mark("they are done"))
            .add_systems(Update, open.run_if(in_state(Screen::Loading)))
            .add_systems(OnExit(Screen::Loading), curtain)
            .add_systems(Update, lift)
            .add_systems(PostUpdate, (fill, show).before(UiSystems::Prepare).run_if(in_state(Screen::Loading)));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            let turn = whole_shapes.after(prepare_assets::<GpuImage>).before(prepare_assets::<RenderMesh>);
            r.add_systems(Render, turn.in_set(RenderSystems::PrepareAssets));
            r.init_resource::<Whole>().add_systems(ExtractSchedule, |mut w: ResMut<Whole>| w.0 = WHOLE.load(Ordering::Relaxed));
            r.add_systems(Render, (frames, crate::eyes::told).in_set(RenderSystems::Cleanup));
        }
    }
}

/// Whether the frame that is being drawn has the whole loading picture.
#[derive(Resource, Default)]
struct Whole(bool);

/// Whether the loading picture was drawn with all that is in it.
pub fn out() -> bool {
    OUT.load(Ordering::Relaxed)
}

/// Tells when the first pictures are out.
fn frames(windows: Query<&ExtractedWindow>, (page, mut shown, mut whole): (Res<Whole>, Local<u32>, Local<u32>)) {
    if page.0 {
        OUT.store(true, Ordering::Relaxed);
    }
    windows.iter().for_each(|w| splash::drawn(w.physical_width > w.physical_height));
    // The picture that is just being drawn may be the one before, and it takes one more to reach the screen.
    if WHOLE.load(Ordering::Relaxed) && *whole < 3 {
        *whole += 1;
        if *whole == 3 {
            splash::done();
            mark("the loading picture is out");
            // Until now Android showed its own.
            #[cfg(feature = "steps")]
            if let Ok(mut c) = crate::pace::CALLED.lock() {
                *c = Some("hidden".into());
            }
        }
    }
    if *shown < 3 && (windows.is_empty() || windows.iter().any(|w| w.swap_chain_texture_format.is_some())) {
        *shown += 1;
        mark(&format!("picture {}", *shown));
    }
}

/// Bytes sent to the graphics card per frame, before the title and after it.
fn bytes(loading: bool) -> usize {
    // A phone sends a megabyte in 5 ms, beside all else it does for a picture.
    if crate::bundle::lean() {
        2 << 20
    } else if loading {
        64 << 20
    } else {
        16 << 20
    }
}

/// Only pictures may wait for a later frame. The engine never draws a thing whose shape came
/// later than the thing itself (Bevy 0.20.1, `specialize_material_meshes`).
fn whole_shapes(mut limit: ResMut<RenderAssetBytesPerFrameLimiter>) {
    limit.max_bytes = None;
    // Without a limit nobody sets the count back.
    limit.bytes_written = default();
}

fn open(
    mut o: ResMut<Opening>,
    (ready, loaded, soon, missing): (Res<Ready>, Option<Res<Loaded>>, Option<Res<Soon>>, Option<Res<Missing>>),
    (kit, server, g, pipes, card): (Res<Kit>, Res<AssetServer>, Res<Gallery>, Res<Pipes>, Option<Res<RenderDevice>>),
    (actors, coming, lit): (Query<&crate::people::Actor>, Query<(), With<Arriving>>, Query<(), (With<Eye>, With<Lit>)>),
    time: Res<Time<Real>>,
    args: Res<Args>,
    (q, mut change): (Res<Quality>, ResMut<Change>),
    mut me: ResMut<Profile>,
    order: Option<Res<Order>>,
    mut next: ResMut<NextState<Screen>>,
    mut limit: ResMut<RenderAssetBytesPerFrame>,
    screen: Option<Res<Beat>>,
) {
    let (dt, card) = (time.delta_secs(), card.as_deref());
    o.time += dt;
    let waiting = pipes.waiting();
    // The light of the sky comes late.
    o.quiet = if waiting == 0 && !lit.is_empty() { o.quiet + 1 } else { 0 };
    o.most = o.most.max(waiting);
    let shaders = if o.most == 0 { 0.0 } else { 1.0 - waiting as f32 / o.most as f32 };
    // A shader that never comes must not keep anybody out.
    let calm = o.quiet > 5 && pipes.pictures() == 0 || o.time > 60.0;
    // How far the bar gets in this act, slower and slower, and how fast, so that it never stands.
    let (room, pace) = match o.act {
        Act::Read => (0.45, 0.4),
        Act::Build => (0.62, 0.4),
        Act::Golfer => (0.93, 0.18),
        Act::View => (0.97, 0.18),
        Act::Measure | Act::Settle => (0.99, 0.4),
    };
    let creep = 1.0 - (-dt * pace).exp();
    let share = match o.act {
        Act::Read => {
            if ready.0 || missing.as_ref().is_some_and(|m| !m.playable) {
                o.turn(Act::Build, card);
            }
            kit.share(&server) * 0.45
        }
        Act::Build => {
            if soon.is_some() || missing.is_some_and(|m| !m.playable) {
                // A script starts its own hole. Without one there is still the menu.
                next.set(Screen::Title);
            } else if !change.waits() && loaded.is_some_and(|l| order.as_ref().is_some_and(|o| l.order == **o)) {
                o.turn(Act::Golfer, card);
            }
            0.45
        }
        Act::Golfer => {
            let here = !actors.is_empty() && coming.is_empty() && actors.iter().all(|a| a.stands());
            if (here || o.time > 15.0) && calm {
                o.turn(Act::View, card);
            }
            0.62 + shaders * 0.18
        }
        Act::View => {
            // Medals are for later pages. On a slow computer nobody waits for them.
            if calm && (g.full() || o.time > 2.0) {
                let known =
                    args.headless || args.tier.is_some() || me.settings.quality.is_some() || me.settings.measured.is_some();
                o.turn(if known { Act::Settle } else { Act::Measure }, card);
            }
            0.8 + shaders * 0.12
        }
        Act::Measure => {
            o.times.push(dt);
            o.work.extend(beat::work());
            // The first few frames still carry the work before them.
            if o.times.len() > 40 || o.time > 3.0 {
                let from = 8.min(o.times.len() - 1);
                let every = display::median(&mut o.times[from..]);
                let work = (o.work.len() > from).then(|| display::median(&mut o.work[from..]));
                let slow = beat::slow(every, work, display::kept(screen.as_deref(), &me), display::slow());
                if let (true, Some(l)) = (slow, q.simpler()) {
                    info!("this computer is slow at {}, trying {}", q.label(), l.label());
                    change.ask(l, &q);
                    o.turn(Act::Build, card);
                } else {
                    (me.settings.measured, me.settings.plain) = (Some(q.tier), q.plain);
                    o.turn(Act::Settle, card);
                }
            }
            0.94
        }
        Act::Settle => {
            o.times.push(dt);
            // A phone shows a picture for two, three or four beats of its screen.
            let most = (display::slow() * 1.35).max(0.04);
            let even = o.times.len() > 5 && o.times.iter().rev().take(5).all(|t| *t < most);
            if (even && o.time > 0.3) || o.time > 1.5 {
                limit.max_bytes = Some(bytes(false));
                let last: Vec<_> = o.times.iter().rev().take(5).rev().map(|t| (t * 1000.0).round()).collect();
                info!("title after {:.1} s, the last frames took {last:?} ms", since());
                next.set(Screen::Title);
            }
            1.0
        }
    };
    let on = o.share + (room - o.share).max(0.0) * creep;
    o.share = on.max(share);
}

/// The bar on the loading picture.
#[derive(Component)]
pub struct Bar;

/// What is going on, in words.
#[derive(Component)]
pub struct Note;

fn fill(
    o: Res<Opening>,
    time: Res<Time<Real>>,
    mut bars: Query<&mut Node, With<Bar>>,
    mut notes: Query<&mut Text, With<Note>>,
    mut shown: Local<f32>,
) {
    // Full before the title comes.
    let step = time.delta_secs() * if o.act == Act::Settle { 14.0 } else { 4.0 };
    *shown += (o.share - *shown).max(0.0) * step.min(1.0);
    bars.iter_mut().for_each(|mut n| n.width = percent(*shown * 100.0));
    let word = match o.act {
        _ if SOFTWARE.load(Ordering::Relaxed) => "No graphics driver found, so this takes some minutes",
        Act::Read => "Cutting the grass",
        Act::Build => "Raking the sand",
        _ if o.time > 1.5 && o.most > 0 => "Getting ready for the first time",
        Act::Golfer => "Cleaning the clubs",
        _ => "Hoisting the flag",
    };
    notes.iter_mut().filter(|n| n.0 != word).for_each(|mut n| n.0 = word.into());
}

static WHOLE: AtomicBool = AtomicBool::new(false);
static OUT: AtomicBool = AtomicBool::new(false);

/// The loading picture waits beside the screen until its letters and shaders are there, so that
/// it comes as a whole.
fn show(
    mut commands: Commands,
    pages: Query<(Entity, Has<Beside>), With<Page>>,
    (pipes, theme, fonts): (Res<Pipes>, Res<Theme>, Res<Assets<Font>>),
    mut here: Local<bool>,
) {
    let whole = theme.known && pipes.page() && theme.fonts.iter().all(|f| fonts.contains(f));
    if !*here && !pages.is_empty() && (whole || since() > 10.0) {
        *here = true;
        WHOLE.store(true, Ordering::Relaxed);
        mark("the loading picture is whole");
    }
    for (e, beside) in &pages {
        if *here && beside {
            commands.entity(e).remove::<Beside>().insert(UiTransform::default());
        } else if !*here && !beside {
            commands.entity(e).insert((Beside, UiTransform::from_translation(Val2::new(percent(0), percent(300)))));
        }
    }
}

/// A page that is not in view yet.
#[derive(Component)]
struct Beside;

/// Covers the change to the title, then goes.
#[derive(Component)]
struct Curtain(f32);

const LIFT: f32 = 0.5;

fn curtain(mut commands: Commands, args: Res<Args>, mut toasts: MessageWriter<Toast>) {
    if SOFTWARE.load(Ordering::Relaxed) {
        toasts.write(Toast {
            kind: ToastKind::Note,
            title: "No graphics driver found".into(),
            text: "The processor draws the game, which is far too slow to play. Install the driver of your graphics card.".into(),
        });
    }
    if args.demo.is_none() {
        veil(&mut commands);
    }
}

/// A cover that lifts.
pub fn veil(commands: &mut Commands) {
    commands.spawn((Curtain(1.0), ui::cover(1.0), GlobalZIndex(90), Pickable::IGNORE));
}

fn lift(mut commands: Commands, time: Res<Time<Real>>, mut all: Query<(Entity, &mut Curtain)>) {
    for (e, mut c) in &mut all {
        c.0 -= time.delta_secs() / LIFT;
        if c.0 <= 0.0 {
            commands.entity(e).despawn();
        } else {
            commands.entity(e).insert(ui::cover(c.0));
        }
    }
}
