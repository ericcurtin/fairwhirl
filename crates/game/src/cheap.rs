// SPDX-License-Identifier: Apache-2.0
//! Simple light for the lowest quality. The engine's own light is written for bigger graphics
//! cards, so its function is swapped for a short one, and the ground leaves out its fine parts.

use crate::quality::{Quality, Tier};
use bevy::{
    ecs::schedule::SingleThreadedExecutor,
    light::cluster::GlobalClusterSettings,
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
        init_gpu_resource,
    },
    shader::{Shader, ShaderDefVal},
};

const LIGHT: &str = include_str!("shaders/cheap.wesl");
const ORIGINAL: &str = "fn apply_pbr_lighting(";
const ASIDE: &str = "fn full_pbr_lighting(";

pub struct CheapPlugin;

impl Plugin for CheapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (swap, flat));
        if crate::bundle::phone() {
            app.add_systems(Startup, |mut c: ResMut<GlobalClusterSettings>| c.gpu_clustering = None);
        }
    }
}

/// The soft shadow of a piece of the interface, while it is not drawn.
#[derive(Component)]
struct Shade(BoxShadow);

/// Soft shadows cover far more of the screen than the pieces they belong to.
fn flat(mut commands: Commands, q: Res<Quality>, drawn: Query<(Entity, &BoxShadow)>, kept: Query<(Entity, &Shade)>) {
    if q.tier == Tier::Lowest {
        drawn.iter().for_each(|(e, s)| _ = commands.entity(e).try_insert(Shade(s.clone())).try_remove::<BoxShadow>());
    } else {
        kept.iter().for_each(|(e, s)| _ = commands.entity(e).try_insert(s.0.clone()).try_remove::<Shade>());
    }
}

/// Without help of the graphics card in sorting what to draw. The plugin of the engine for this is
/// told in `studio.rs`, and the rest of the engine must know too.
fn unsorted(mut s: ResMut<GpuPreprocessingSupport>) {
    s.max_supported_mode = GpuPreprocessingMode::None;
}

/// Phones have small processors. Handing hundreds of short systems to several threads costs them
/// more than the systems do, so each of the two worlds stays on its own thread. Call this last.
pub fn lean(app: &mut App, sort: bool) {
    // Metal wants its surface made on the main thread.
    if !crate::bundle::phone() || cfg!(target_vendor = "apple") {
        return;
    }
    let all = |w: &mut World| {
        for (_, s) in w.resource_mut::<Schedules>().iter_mut() {
            s.set_executor(SingleThreadedExecutor::new());
        }
    };
    all(app.world_mut());
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        if !sort {
            r.add_systems(RenderStartup, unsorted.after(init_gpu_resource::<GpuPreprocessingSupport>));
        }
        all(r.world_mut());
    }
}

/// The engine's file for this quality, if it is another one than `now`.
fn wanted(now: &str, low: bool) -> Option<String> {
    match (low, now.strip_suffix(LIGHT)) {
        (true, None) => Some(now.replacen(ORIGINAL, ASIDE, 1) + LIGHT),
        (false, Some(rest)) => Some(rest.replacen(ASIDE, ORIGINAL, 1)),
        _ => None,
    }
}

/// Shaders arrive one after the other, and the quality can change later. Our own have parts
/// for `LOW`.
fn swap(q: Res<Quality>, mut news: MessageReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>) {
    let fresh = news.read().any(|e| matches!(e, AssetEvent::Added { .. }));
    if !fresh && !q.is_changed() {
        return;
    }
    let low = q.tier == Tier::Lowest;
    let flag = ShaderDefVal::Bool("LOW".into(), true);
    let mut texts = vec![];
    let mut own = vec![];
    for (id, s) in shaders.iter() {
        if s.path.ends_with("bevy_pbr/render/pbr_functions.wesl") {
            texts.extend(wanted(s.source.as_str(), low).map(|t| (id, Shader::from_wesl(t, s.path.clone()))));
        } else if s.path.starts_with("embedded://fairwhirl/") && s.shader_defs.contains(&flag) != low {
            own.push(id);
        }
    }
    for (id, new) in texts {
        if let Some(mut s) = shaders.get_mut(id) {
            (s.source, s.imports) = (new.source, new.imports);
        }
    }
    for id in own {
        if let Some(mut s) = shaders.get_mut(id) {
            if low { s.shader_defs.push(flag.clone()) } else { s.shader_defs.retain(|d| *d != flag) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_is_swapped_and_back() {
        let full = "// top\nfn apply_pbr_lighting(\n    in: X,\n) {}\n";
        let low = wanted(full, true).unwrap();
        assert!(low.contains(ASIDE) && low.ends_with(LIGHT));
        assert_eq!(wanted(&low, true), None);
        assert_eq!(wanted(&low, false).unwrap(), full);
        assert_eq!(wanted(full, false), None);
    }
}
