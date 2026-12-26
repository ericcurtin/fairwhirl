// SPDX-License-Identifier: Apache-2.0
//! Simple light for the lowest quality. The engine's own light is written for bigger graphics
//! cards, so short functions take its place, and ground and water have shaders of their own.

use crate::quality::{Quality, Tier};
use crate::short::wanted;
use bevy::{
    light::cluster::GlobalClusterSettings,
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
        init_gpu_resource,
    },
    shader::{Shader, ShaderDefVal},
};

pub struct CheapPlugin;

impl Plugin for CheapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (swap, flat));
        if crate::bundle::lean() {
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

/// On phones the processor sorts what to draw, unless `sort` leaves it to the graphics card.
pub fn lean(app: &mut App, sort: bool) {
    if !sort
        && crate::bundle::lean()
        && let Some(r) = app.get_sub_app_mut(RenderApp)
    {
        r.add_systems(RenderStartup, unsorted.after(init_gpu_resource::<GpuPreprocessingSupport>));
        crate::order::near_first(app);
    }
}

/// Leaves glow against the sun from Medium on.
fn leaves(path: &str, tier: Tier) -> Option<Vec<ShaderDefVal>> {
    let ours = ["fairwhirl/shaders/foliage.wesl", "fairwhirl/shaders/woods.wesl"].iter().any(|f| path.ends_with(f));
    ours.then(|| if tier >= Tier::Medium { vec![ShaderDefVal::Bool("GLOW".into(), true)] } else { vec![] })
}

/// Shaders arrive one after the other, and the quality can change later.
fn swap(q: Res<Quality>, mut news: MessageReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>) {
    let fresh = news.read().any(|e| matches!(e, AssetEvent::Added { .. }));
    if !fresh && !q.is_changed() {
        return;
    }
    let low = q.tier == Tier::Lowest;
    let texts: Vec<_> = shaders
        .iter()
        .filter_map(|(id, s)| Some((id, Shader::from_wesl(wanted(&s.path, s.source.as_str(), low)?, s.path.clone()))))
        .collect();
    for (id, new) in texts {
        if let Some(mut s) = shaders.get_mut(id) {
            (s.source, s.imports) = (new.source, new.imports);
        }
    }
    let flags: Vec<_> =
        shaders.iter().filter_map(|(id, s)| Some((id, leaves(&s.path, q.tier).filter(|f| *f != s.shader_defs)?))).collect();
    for (id, new) in flags {
        if let Some(mut s) = shaders.get_mut(id) {
            s.shader_defs = new;
        }
    }
}
