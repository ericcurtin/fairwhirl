// SPDX-License-Identifier: Apache-2.0
//! While another app is in front the game is silent, and when memory is scarce it gives back
//! the world. Coming back the hole is built again under a cover, with the round as it was.

use crate::{
    opening::veil,
    ui,
    world::{Loaded, Order, Ready, kit, land, plants, sites, water, woods},
};
use bevy::{
    asset::AssetTrackingSystems,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PollType, renderer::RenderDevice},
    window::AppLifecycle,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Less than this left for all apps, in bytes, and the world goes.
const SCARCE: u64 = 1_200_000_000;

/// The graphics card should finish and let go before the game stands still.
static DRAIN: AtomicBool = AtomicBool::new(false);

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
        app.add_systems(PreUpdate, turn.before(AssetTrackingSystems)).add_systems(Update, uncover);
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, drain.in_set(RenderSystems::Cleanup));
        }
    }
}

fn drain(card: Res<RenderDevice>) {
    if DRAIN.swap(false, Ordering::Relaxed) {
        card.poll(PollType::wait_indefinitely()).ok();
    }
}

/// Bytes that all apps together could still get.
fn left() -> Option<u64> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    Some(line.trim().split(' ').next()?.parse::<u64>().ok()? << 10)
}

fn turn(w: &mut World) {
    let news: Vec<AppLifecycle> = w.resource_mut::<Messages<AppLifecycle>>().iter_current_update_messages().copied().collect();
    for n in news {
        match n {
            AppLifecycle::Suspended => {
                hush(w, true);
                let short = left().is_some_and(|b| b < SCARCE) || w.contains_resource::<Always>();
                info!("in the background, {} MB left for all apps", left().unwrap_or(0) / 1_000_000);
                if short && w.contains_resource::<Loaded>() && !w.contains_resource::<Gone>() {
                    give_back(w);
                    w.insert_resource(Gone);
                }
            }
            AppLifecycle::Running => {
                hush(w, false);
                if w.remove_resource::<Gone>().is_some() {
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

fn hush(w: &mut World, quiet: bool) {
    let mut all = w.query::<AnyOf<(&AudioSink, &SpatialAudioSink)>>();
    for (a, b) in all.iter(w) {
        let turn = |s: &dyn AudioSinkPlayback| if quiet { s.pause() } else { s.play() };
        a.into_iter().for_each(|s| turn(s));
        b.into_iter().for_each(|s| turn(s));
    }
}

/// The hole, its models and pictures. People on the screen stay.
fn give_back(w: &mut World) {
    let root = w.resource::<Loaded>().root;
    if let Ok(e) = w.get_entity_mut(root) {
        e.despawn();
    }
    w.remove_resource::<plants::Nursery>();
    w.remove_resource::<sites::Yard>();
    w.remove_resource::<crate::world::grass::Lawn>();
    w.resource_mut::<kit::Kit>().models.retain(|n, _| n.starts_with("people/"));
    w.insert_resource(land::GroundArt::default());
    w.resource_mut::<Ready>().0 = false;
    // A model holds its parts, and those hold theirs. The engine takes a frame for each step.
    for _ in 0..3 {
        settle::<Gltf>(w);
        settle::<GltfNode>(w);
        settle::<GltfMesh>(w);
        settle::<GltfMaterial>(w);
        settle::<StandardMaterial>(w);
        settle::<kit::FoliageMaterial>(w);
        settle::<woods::WoodsMaterial>(w);
        settle::<land::GroundMaterial>(w);
        settle::<water::WaterMaterial>(w);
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

fn uncover(mut commands: Commands, covers: Query<Entity, With<Cover>>, loaded: Option<Res<Loaded>>, mut wait: Local<u32>) {
    if covers.is_empty() {
        return;
    }
    // A few frames, so that everything is on the graphics card.
    *wait = if loaded.is_some_and(|l| l.is_changed()) { 12 } else { wait.saturating_sub(1) };
    if *wait == 1 {
        covers.iter().for_each(|e| commands.entity(e).despawn());
        veil(&mut commands);
    }
}
