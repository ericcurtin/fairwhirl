// SPDX-License-Identifier: Apache-2.0
//! Counts shaders that are still being prepared, so a hole is only shown
//! once it can be drawn whole.

use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// How many are waiting, and whether text and buttons have been drawn.
#[derive(Resource, Clone, Default)]
pub struct Pipes(Arc<AtomicUsize>, Arc<AtomicBool>);

impl Pipes {
    pub fn waiting(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
    pub fn page(&self) -> bool {
        self.1.load(Ordering::Relaxed)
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

fn count(cache: Res<PipelineCache>, pipes: Res<Pipes>, mut told: Local<usize>, mut ready: Local<bool>) {
    if !pipes.page() {
        // They are drawn in the frame after the one that found them ready.
        pipes.1.store(*ready, Ordering::Relaxed);
        let mut own = cache.pipelines().filter(|p| match &p.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => d.label.as_ref().is_some_and(|l| l.starts_with("ui_")),
            _ => false,
        });
        *ready =
            own.next().is_some_and(|first| [first].into_iter().chain(own).all(|p| matches!(p.state, CachedPipelineState::Ok(_))));
    }
    pipes.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
    if crate::pace::on() {
        tell(&cache, &mut told);
    }
}

/// Names every new shader with what sets it apart from the one most like it.
fn tell(cache: &PipelineCache, told: &mut usize) {
    let list = || {
        cache.pipelines().filter_map(|p| match &p.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => {
                let mut all: Vec<String> = d.vertex.shader_defs.iter().map(|x| format!("v:{x:?}")).collect();
                if let Some(f) = &d.fragment {
                    all.extend(f.shader_defs.iter().map(|x| format!("f:{x:?}")));
                    all.push(format!("{:?}", f.shader.path()));
                    all.push(format!(
                        "{:?}",
                        f.targets.iter().flatten().map(|t| (t.format, t.blend.is_some())).collect::<Vec<_>>()
                    ));
                }
                all.push(format!("{:?} {:?} {:?}", d.multisample, d.primitive, d.depth_stencil));
                all.push(format!("{:?}", d.vertex.buffers));
                Some((d.label.clone().unwrap_or_default(), all))
            }
            _ => None,
        })
    };
    let all: Vec<_> = list().collect();
    for i in *told..all.len() {
        let (name, mine) = &all[i];
        let odd = |other: &Vec<String>| {
            let less = other.iter().filter(|x| !mine.contains(x)).map(|x| format!("-{x}"));
            mine.iter().filter(|x| !other.contains(x)).map(|x| format!("+{x}")).chain(less).collect::<Vec<_>>()
        };
        let near = all[..i].iter().filter(|x| x.0 == *name).map(|x| odd(&x.1)).min_by_key(|x| x.len());
        info!("new shader {name}: {}", near.map_or("first of its kind".into(), |x| x.join(" ")));
    }
    *told = all.len();
}
