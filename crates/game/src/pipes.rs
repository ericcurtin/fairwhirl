// SPDX-License-Identifier: Apache-2.0
//! Counts shaders that are still being prepared, so a hole is only shown
//! once it can be drawn whole.

use crate::app::{Screen, Toast, ToastKind};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::{PrepareNextFrameAssets, RenderAssets},
        render_resource::{CachedPipeline, CachedPipelineState, PipelineCache, PipelineDescriptor},
        texture::GpuImage,
    },
    ui_render::{ExtractedUiItem, ExtractedUiNodes},
};
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

/// How many are waiting, whether text and buttons have been drawn, the names of those that failed, and
/// how many pictures are on their way to the graphics card.
#[derive(Resource, Clone, Default)]
pub struct Pipes(Arc<AtomicUsize>, Arc<AtomicBool>, Arc<Mutex<BTreeSet<String>>>, Arc<AtomicUsize>);

impl Pipes {
    pub fn waiting(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Pictures that have not reached the graphics card yet.
    pub fn pictures(&self) -> usize {
        self.3.load(Ordering::Relaxed)
    }

    /// Whether all of the loading page can be drawn.
    pub fn page(&self) -> bool {
        self.1.load(Ordering::Relaxed)
    }
}

pub struct PipesPlugin;

impl Plugin for PipesPlugin {
    fn build(&self, app: &mut App) {
        let p = Pipes::default();
        app.insert_resource(p.clone()).add_systems(Update, confess.run_if(not(in_state(Screen::Loading))));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(p).add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Without one of its shaders a part of the world is not there. Then the player should know why.
fn confess(pipes: Res<Pipes>, mut told: Local<bool>, mut toasts: MessageWriter<Toast>) {
    if *told {
        return;
    }
    let Ok(failed) = pipes.2.lock() else { return };
    if !failed.is_empty() {
        *told = true;
        let names: Vec<_> = failed.iter().map(String::as_str).collect();
        toasts.write(Toast {
            kind: ToastKind::Note,
            title: "Part of the picture is missing".into(),
            text: format!("The graphics driver refused: {}. Fairwhirl {}", names.join(", "), crate::VERSION),
        });
    }
}

/// Whether letters and pictures of the interface have reached the graphics card.
fn there(nodes: &ExtractedUiNodes, images: &RenderAssets<GpuImage>) -> bool {
    let all = || nodes.uinodes.values().flat_map(|(_, n)| n.values());
    all().any(|n| matches!(n.item, ExtractedUiItem::Glyphs { .. }))
        && all().all(|n| n.image == AssetId::default() || images.get(n.image).is_some())
}

fn count(
    (cache, pipes): (Res<PipelineCache>, Res<Pipes>),
    (nodes, images): (Option<Res<ExtractedUiNodes>>, Res<RenderAssets<GpuImage>>),
    later: Res<PrepareNextFrameAssets<GpuImage>>,
    (mut told, mut quiet, mut stuck, mut seen): (Local<usize>, Local<u32>, Local<u32>, Local<usize>),
) {
    let still: BTreeSet<_> = cache.waiting_pipelines().collect();
    let waiting = still.len();
    pipes.0.store(waiting, Ordering::Relaxed);
    pipes.3.store(later.waiting(), Ordering::Relaxed);
    if !pipes.page() {
        let whole = cache.interface_is_ready() && nodes.is_none_or(|n| there(&n, &images));
        pipes.1.store(whole, Ordering::Relaxed);
    }
    *quiet = if waiting == 0 { quiet.saturating_add(1) } else { 0 };
    *stuck = if waiting == 0 { 0 } else { stuck.saturating_add(1) };
    if *stuck == 900 {
        for (i, p) in cache.pipelines().enumerate().filter(|(i, _)| still.contains(i)) {
            let name = match &p.descriptor {
                PipelineDescriptor::RenderPipelineDescriptor(d) => format!("{:?} {:?}", d.label, d.vertex.shader),
                PipelineDescriptor::ComputePipelineDescriptor(d) => format!("{:?} {:?}", d.label, d.shader),
                PipelineDescriptor::MeshPipelineDescriptor(d) => format!("{:?}", d.label),
            };
            warn!("still waits: {i} {name} {:?}", p.state);
        }
    }
    // The next start takes them from the disk.
    if *quiet == 60 {
        cache.keep();
        cache.drop_modules();
    }
    // What still waits may lack a file that comes later.
    let bad = |p: &(usize, _)| !still.contains(&p.0);
    let failed: Vec<_> = cache
        .pipelines()
        .enumerate()
        .filter(|(_, p)| matches!(p.state, CachedPipelineState::Err(_)))
        .filter(bad)
        .map(|(_, p)| match &p.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => d.label.clone(),
            PipelineDescriptor::ComputePipelineDescriptor(d) => d.label.clone(),
            PipelineDescriptor::MeshPipelineDescriptor(d) => d.label.clone(),
        })
        .collect();
    if failed.len() > *seen
        && let Ok(mut all) = pipes.2.lock()
    {
        all.extend(failed.iter().map(|n| n.as_deref().unwrap_or("a shader without a name").to_string()));
    }
    *seen = failed.len();
    if crate::pace::on() {
        tell(&cache, &mut told);
    }
}

/// Names every new shader with what sets it apart from the one most like it.
fn tell(cache: &PipelineCache, told: &mut usize) {
    let own = |p: &&CachedPipeline| matches!(p.descriptor, PipelineDescriptor::RenderPipelineDescriptor(_));
    if cache.pipelines().filter(own).count() == *told {
        return;
    }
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
