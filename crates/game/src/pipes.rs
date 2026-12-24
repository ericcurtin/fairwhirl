// SPDX-License-Identifier: Apache-2.0
//! Counts shaders that are still being prepared, so a hole is only shown
//! once it can be drawn whole.

use bevy::{
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Resource, Clone, Default)]
pub struct Pipes(Arc<AtomicUsize>);

impl Pipes {
    pub fn waiting(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

pub struct PipesPlugin;

impl Plugin for PipesPlugin {
    fn build(&self, app: &mut App) {
        let p = Pipes::default();
        app.insert_resource(p.clone());
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(p).add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
    }
}

fn count(cache: Res<PipelineCache>, pipes: Res<Pipes>) {
    pipes.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}
