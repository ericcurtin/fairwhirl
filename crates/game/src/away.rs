// SPDX-License-Identifier: Apache-2.0
//! While another app is in front the game is silent, and when memory is scarce it gives back
//! the world. Coming back the hole is built again under a cover, with the round as it was.
//! In front it makes do with less when memory runs out, and gets a new surface when it lost its own.

#[cfg(target_os = "android")]
use crate::app::Screen;
use crate::{
    audio::Hush,
    opening::veil,
    people::skin::SkinMaterial,
    quality::{Quality, Tier},
    ui,
    world::{Loaded, Order, Ready, grass, kit, land, moving, plants, sites, sky, water, woods},
};
use bevy::{
    asset::AssetTrackingSystems,
    ecs::message::MessageCursor,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode, GltfPrimitive, GltfSkin},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::PollType,
        renderer::RenderDevice,
        view::window::{ExtractedWindow, SurfaceData},
    },
    window::AppLifecycle,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Less than this left for all apps, in bytes, and the world goes.
const SCARCE: u64 = 1_200_000_000;

/// Less than this in front, and the game makes do with less.
const DIRE: u64 = 450_000_000;

/// With this much left before a course is loaded, a phone gets the finer ground. The course itself takes
/// about half a gigabyte, and then there is still more than [`SCARCE`].
const ROOMY: u64 = SCARCE + 500_000_000;

pub fn roomy() -> bool {
    left().is_some_and(|b| b > ROOMY)
}

/// Frames without a picture to draw on before the surface counts as lost.
const LOST: u32 = 30;

/// The graphics card should finish and let go before the game stands still.
static DRAIN: AtomicBool = AtomicBool::new(false);

/// Tests act as if the surface was lost.
pub static PRETEND: AtomicBool = AtomicBool::new(false);

/// Tests give the world back whatever memory there is.
#[derive(Resource)]
pub struct Always;

/// Nothing is loaded while this is here.
#[derive(Resource)]
pub struct Gone;

/// Covers the screen until the hole is there again.
#[derive(Component)]
struct Cover;

pub struct AwayPlugin;

impl Plugin for AwayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, turn.before(AssetTrackingSystems)).add_systems(Update, (uncover, thrift));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, (drain, resurface).in_set(RenderSystems::Cleanup));
            r.init_resource::<Blank>().add_systems(Render, look.after(RenderSystems::PrepareViews).before(RenderSystems::Render));
        }
    }
}

fn drain(card: Res<RenderDevice>) {
    if DRAIN.swap(false, Ordering::Relaxed) {
        card.poll(PollType::wait_indefinitely()).ok();
        purge();
    }
}

/// Gives free memory of the program back to the system.
fn purge() {
    // SAFETY: asks the allocator to tidy up, which is allowed at any time.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    // M_PURGE, of Android 9 and later.
    #[cfg(target_os = "android")]
    unsafe {
        unsafe extern "C" {
            fn mallopt(what: i32, value: i32) -> i32;
        }
        mallopt(-101, 0);
    }
}

/// The engine only reports a lost surface and would never draw again. Without one it makes a new one.
fn resurface(mut commands: Commands, windows: Query<Entity, With<SurfaceData>>, mut blank: ResMut<Blank>) {
    if blank.0 < LOST {
        return;
    }
    warn!("nothing to draw on for {} frames, asking for a new surface", blank.0);
    blank.0 = 0;
    PRETEND.store(false, Ordering::Relaxed);
    windows.iter().for_each(|e| _ = commands.entity(e).remove::<SurfaceData>());
}

/// Frames in a row without anything to draw on.
#[derive(Resource, Default)]
struct Blank(u32);

fn look(windows: Query<&ExtractedWindow, With<SurfaceData>>, mut blank: ResMut<Blank>) {
    let none = windows.iter().any(|w| w.swap_chain_texture.is_none()) || PRETEND.load(Ordering::Relaxed);
    blank.0 = if none { blank.0 + 1 } else { 0 };
}

/// Bytes that this app could still get.
#[cfg(target_os = "ios")]
fn left() -> Option<u64> {
    unsafe extern "C" {
        safe fn os_proc_available_memory() -> usize;
    }
    Some(os_proc_available_memory() as u64).filter(|b| *b > 0)
}

/// Bytes that all apps together could still get.
#[cfg(not(target_os = "ios"))]
fn left() -> Option<u64> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    Some(line.trim().split(' ').next()?.parse::<u64>().ok()? << 10)
}

pub fn turn(w: &mut World, mut seen: Local<MessageCursor<AppLifecycle>>) {
    let news: Vec<AppLifecycle> = seen.read(w.resource::<Messages<AppLifecycle>>()).copied().collect();
    for n in news {
        match n {
            AppLifecycle::Suspended => {
                w.insert_resource(Hush(true));
                #[cfg(target_os = "android")]
                {
                    let playing = *w.resource::<State<Screen>>().get() == Screen::Play;
                    crate::update::away(!playing);
                    android::leave_when_closed();
                }
                let short = left().is_some_and(|b| b < SCARCE) || w.contains_resource::<Always>();
                info!("in the background, {} MB left for all apps", left().unwrap_or(0) / 1_000_000);
                if short && w.contains_resource::<Loaded>() && !w.contains_resource::<Gone>() {
                    give_back(w);
                    w.insert_resource(Gone);
                }
            }
            AppLifecycle::Running => {
                w.insert_resource(Hush(false));
                #[cfg(target_os = "android")]
                {
                    crate::update::away(false);
                    android::stay();
                }
                if w.remove_resource::<Gone>().is_some() {
                    let server = w.resource::<AssetServer>().clone();
                    w.resource_mut::<kit::Kit>().load_crowd(&server);
                    w.spawn((Cover, ui::cover(1.0), GlobalZIndex(90), Pickable::IGNORE));
                    if let Some(mut o) = w.get_resource_mut::<Order>() {
                        o.set_changed();
                    }
                }
            }
            _ => {}
        }
    }
}

/// The engine does not pass on the warnings of the system, so this looks for itself.
fn thrift(time: Res<Time<Real>>, mut kit: ResMut<kit::Kit>, mut q: ResMut<Quality>, mut next: Local<f32>, mut told: Local<bool>) {
    if !crate::bundle::lean() || time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 3.0;
    let Some(l) = left().filter(|l| *l < DIRE) else {
        *told = false;
        return;
    };
    if !std::mem::replace(&mut *told, true) {
        warn!("only {} MB of memory left", l / 1_000_000);
        kit.dismiss();
        kit.stay = true;
        if q.tier > Tier::Lowest {
            *q = Quality::new(Tier::Lowest);
        }
    }
}

/// The hole with everybody on it, the models and pictures.
fn give_back(w: &mut World) {
    let root = w.resource::<Loaded>().root;
    if let Ok(e) = w.get_entity_mut(root) {
        e.despawn();
    }
    w.remove_resource::<Loaded>();
    w.remove_resource::<plants::Nursery>();
    w.remove_resource::<sites::Yard>();
    w.remove_resource::<grass::Lawn>();
    let mut kit = w.resource_mut::<kit::Kit>();
    kit.models.clear();
    kit.dismiss();
    kit.stay = false;
    w.insert_resource(land::GroundArt::default());
    w.resource_mut::<Ready>().0 = false;
    // A model holds its parts, and those hold theirs. The engine takes a frame for each step.
    for _ in 0..3 {
        settle::<Gltf>(w);
        settle::<WorldAsset>(w);
        settle::<GltfSkin>(w);
        settle::<GltfPrimitive>(w);
        settle::<GltfNode>(w);
        settle::<GltfMesh>(w);
        settle::<GltfMaterial>(w);
        settle::<StandardMaterial>(w);
        settle::<kit::FoliageMaterial>(w);
        settle::<woods::WoodsMaterial>(w);
        settle::<land::GroundMaterial>(w);
        settle::<water::WaterMaterial>(w);
        settle::<sky::SkyMaterial>(w);
        settle::<grass::GrassMaterial>(w);
        settle::<moving::FlowMaterial>(w);
        settle::<SkinMaterial>(w);
        settle::<Mesh>(w);
        settle::<Image>(w);
    }
    DRAIN.store(true, Ordering::Relaxed);
}

fn settle<A: Asset>(w: &mut World) {
    if let Err(e) = w.run_system_cached(Assets::<A>::track_assets) {
        warn!("could not let go of something: {e}");
    }
}

fn uncover(
    mut commands: Commands,
    covers: Query<Entity, With<Cover>>,
    whole: crate::world::Whole,
    time: Res<Time<Real>>,
    (mut calm, mut since): (Local<u32>, Local<f32>),
) {
    if covers.is_empty() {
        (*calm, *since) = (0, 0.0);
        return;
    }
    // A few frames with everything and everybody there. A model that never comes must not keep anybody out.
    *calm = if whole.drawn() { *calm + 1 } else { 0 };
    *since += time.delta_secs();
    if *calm == 8 || *since > 20.0 {
        covers.iter().for_each(|e| commands.entity(e).despawn());
        veil(&mut commands);
    }
}

/// Android can close the screen of the game and keep the program. It cannot open a second one,
/// so it ends with the screen, and the next start is a fresh one.
#[cfg(target_os = "android")]
pub mod android {
    use bevy::android::ANDROID_APP;
    use jni::{JavaVM, jni_sig, jni_str, objects::JObject, refs::Global};
    use std::{
        sync::atomic::{AtomicU32, Ordering},
        thread,
        time::Duration,
    };

    /// Counts comings and goings. Odd while away.
    static TURN: AtomicU32 = AtomicU32::new(0);

    pub fn stay() {
        TURN.fetch_add(TURN.load(Ordering::Relaxed) % 2, Ordering::Relaxed);
    }

    pub fn leave_when_closed() {
        stay();
        let mine = TURN.fetch_add(1, Ordering::Relaxed) + 1;
        thread::spawn(move || {
            while TURN.load(Ordering::Relaxed) == mine {
                if closed() {
                    leave();
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }

    /// At once: tidying up while the graphics driver still works can crash.
    pub fn leave() -> ! {
        // SAFETY: ends the program, nothing runs after it.
        unsafe { libc::_exit(0) }
    }

    /// Back to what was there before the game, which waits as after the home button.
    pub fn aside() {
        let Some(app) = ANDROID_APP.get() else { return };
        let own = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            // SAFETY: the machine this app runs in.
            let vm = unsafe { JavaVM::from_raw(own.vm_as_ptr().cast()) };
            let raw = own.activity_as_ptr() as jni::sys::jobject;
            let done = vm.attach_current_thread(|env| {
                // SAFETY: a global reference that lives as long as `own`.
                let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
                env.call_method(activity.as_ref(), jni_str!("moveTaskToBack"), jni_sig!("(Z)Z"), &[true.into()])?.z()
            });
            if let Err(e) = done {
                bevy::log::warn!("cannot step aside: {e}");
            }
        }));
    }

    fn closed() -> bool {
        let Some(app) = ANDROID_APP.get() else { return false };
        // SAFETY: the machine this app runs in.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        vm.attach_current_thread(|env| {
            // SAFETY: a global reference that lives as long as `app`.
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            env.call_method(activity.as_ref(), jni_str!("isDestroyed"), jni_sig!("()Z"), &[])?.z()
        })
        .unwrap_or(false)
    }
}
