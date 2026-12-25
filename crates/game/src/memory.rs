// SPDX-License-Identifier: Apache-2.0
//! How much memory the game takes, in the log at every step of the start and at each hole.
//! `--memory` adds a line every ten seconds and the largest pictures.

use crate::{studio::Args, world::Loaded};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp,
        mesh::allocator::{MeshAllocator, MeshAllocatorSettings},
        render_asset::RenderAssets,
        renderer::RenderDevice,
        slab_allocator::SlabAllocatorSettings,
        texture::GpuImage,
    },
};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};

/// Bytes on the graphics card, counted where it is used.
static PICTURES: AtomicU64 = AtomicU64::new(0);
static SHAPES: AtomicU64 = AtomicU64::new(0);
static LARGEST: Mutex<Vec<(u64, AssetId<Image>, String)>> = Mutex::new(vec![]);

pub struct MemoryPlugin;

impl Plugin for MemoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, watch);
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, count);
            if crate::bundle::phone() {
                // Buffers for shapes otherwise grow to 40 MB and stay while anything in them does.
                let all = SlabAllocatorSettings { max_slab_size: 12 << 20, large_threshold: 6 << 20, ..default() };
                r.insert_resource(MeshAllocatorSettings { slab_allocator_settings: all, ..default() });
            }
        }
    }
}

/// Bytes of a picture with all its levels and layers.
fn bytes(i: &GpuImage) -> u64 {
    let d = &i.texture_descriptor;
    let (bw, bh) = d.format.block_dimensions();
    let each = d.format.block_copy_size(None).unwrap_or(4) as u64;
    let level = |l: u32| {
        let side = |s: u32, b: u32| (s >> l).max(1).div_ceil(b) as u64;
        side(d.size.width, bw) * side(d.size.height, bh) * each
    };
    (0..d.mip_level_count).map(level).sum::<u64>() * (d.size.depth_or_array_layers * d.sample_count) as u64
}

fn count(images: Res<RenderAssets<GpuImage>>, shapes: Option<Res<MeshAllocator>>, mut last: Local<usize>) {
    let n = images.iter().count();
    SHAPES.store(shapes.map_or(0, |s| s.slabs_size()), Relaxed);
    if std::mem::replace(&mut *last, n) == n {
        return;
    }
    let mut all: Vec<_> = images
        .iter()
        .map(|(id, i)| {
            let d = &i.texture_descriptor;
            (bytes(i), id, format!("{}x{}x{} {:?}", d.size.width, d.size.height, d.size.depth_or_array_layers, d.format))
        })
        .collect();
    PICTURES.store(all.iter().map(|a| a.0).sum(), Relaxed);
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    all.truncate(300);
    if let Ok(mut l) = LARGEST.lock() {
        *l = all;
    }
}

/// Memory of this program and its highest value so far, where the system tells.
pub fn own() -> Option<(u64, u64)> {
    let all = std::fs::read_to_string("/proc/self/status").ok()?;
    let find = |k: &str| all.lines().find_map(|l| l.strip_prefix(k)?.trim().split(' ').next()?.parse::<u64>().ok());
    Some((find("VmRSS:")? << 10, find("VmHWM:")? << 10))
}

/// One line in the log. `at` says when.
pub fn note(at: &str, card: Option<&RenderDevice>) {
    let mb = |b: u64| b / 1_000_000;
    let own = own().map_or("not known".into(), |(now, most)| format!("{} MB, at most {}", mb(now), mb(most)));
    let report = card.and_then(|c| c.wgpu_device().generate_allocator_report());
    let card = report
        .map_or(String::new(), |r| format!(" {} MB used in {} MB of", mb(r.total_allocated_bytes), mb(r.total_reserved_bytes)));
    info!(
        "memory at {at}: program {own}; graphics{card} pictures {} MB, shapes {} MB",
        mb(PICTURES.load(Relaxed)),
        mb(SHAPES.load(Relaxed))
    );
}

fn watch(
    args: Res<Args>,
    loaded: Option<Res<Loaded>>,
    card: Option<Res<RenderDevice>>,
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut next: Local<f32>,
    mut soon: Local<u32>,
) {
    let card = card.as_deref();
    if let Some(l) = loaded.filter(|l| l.is_changed()) {
        note(&format!("course {} hole {}", l.order.course + 1, l.order.hole + 1), card);
        // Again when it has reached the graphics card.
        *soon = 90;
    }
    if *soon > 0 {
        *soon -= 1;
        if *soon == 0 {
            note("the hole in view", card);
        }
    }
    if !args.memory || time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 10.0;
    note(&format!("{:.0} s", time.elapsed_secs()), card);
    largest(&server, card);
}

pub fn largest(server: &AssetServer, card: Option<&RenderDevice>) {
    if let Some(r) = card.and_then(|c| c.wgpu_device().generate_allocator_report()) {
        let mut all = bevy::platform::collections::HashMap::<String, (u64, usize)>::new();
        for a in &r.allocations {
            let e = all.entry(a.name.clone()).or_default();
            *e = (e.0 + a.size, e.1 + 1);
        }
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1.0));
        info!("  {} blocks", r.blocks.len());
        for (n, (b, k)) in all.into_iter().take(24) {
            info!("  {:5.1} MB in {k} of {n}", b as f64 / 1e6);
        }
    }
    let all = LARGEST.lock().map(|l| l.clone()).unwrap_or_default();
    let mut same = bevy::platform::collections::HashMap::<&str, (u64, usize)>::new();
    for (n, _, what) in all.iter().filter(|p| server.get_path(p.1).is_none()) {
        let e = same.entry(what).or_default();
        *e = (e.0 + n, e.1 + 1);
    }
    let mut same: Vec<_> = same.into_iter().collect();
    same.sort_by_key(|a| std::cmp::Reverse(a.1.0));
    for (what, (n, k)) in same.into_iter().take(12) {
        info!("  {:5.1} MB in {k} drawn here, {what}", n as f64 / 1e6);
    }
    for (n, id, what) in all.into_iter().take(16) {
        info!("  {:5.1} MB {what} {}", n as f64 / 1e6, server.get_path(id).map_or(String::new(), |p| p.to_string()));
    }
}
