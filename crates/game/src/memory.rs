// SPDX-License-Identifier: Apache-2.0
//! How much memory the game takes, in the log at every step of the start and at each hole.
//! `--memory` adds a line every ten seconds and the largest pictures.

use crate::{studio::Args, world::Loaded};
use bevy::{
    asset::RenderAssetUsages,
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
use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

/// Bytes on the graphics card, counted where it is used.
static PICTURES: AtomicU64 = AtomicU64::new(0);
static SHAPES: AtomicU64 = AtomicU64::new(0);
static LARGEST: Mutex<Vec<(u64, AssetId<Image>, String)>> = Mutex::new(vec![]);

pub struct MemoryPlugin;

impl Plugin for MemoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, watch);
        if crate::bundle::lean() {
            app.add_systems(Update, forget);
        }
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, count);
            if crate::bundle::lean() {
                // Buffers for shapes otherwise grow to 40 MB and stay while anything in them does.
                let all = SlabAllocatorSettings { max_slab_size: 12 << 20, large_threshold: 6 << 20, ..default() };
                r.insert_resource(MeshAllocatorSettings { slab_allocator_settings: all, ..default() });
            }
        }
    }
}

/// Of a model's shape the game itself only needs to know where the corners are, and for people which bone moves
/// them. The rest is on the graphics card by then. Nobody is told of this change, or it would be sent again.
/// Who wants to change such a shape while the game runs takes a copy when it arrives.
pub fn forget(
    mut news: MessageReader<AssetEvent<Mesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (server, time): (Res<AssetServer>, Res<Time<Real>>),
    mut later: Local<VecDeque<(f32, AssetId<Mesh>)>>,
) {
    let now = time.elapsed_secs();
    let new = news.read().filter_map(|e| if let AssetEvent::Added { id } = e { Some(*id) } else { None });
    later.extend(new.filter(|id| server.get_path(*id).is_some()).map(|id| (now + 2.0, id)));
    for _ in 0..8 {
        let Some((_, id)) = later.pop_front_if(|l| l.0 < now) else { return };
        if let Some(m) = meshes.get_mut_untracked(id) {
            lighten(m);
        }
    }
}

fn lighten(m: &mut Mesh) {
    // What is left must never replace the whole one on the card.
    m.asset_usage = RenderAssetUsages::MAIN_WORLD;
    let kept = [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_JOINT_INDEX, Mesh::ATTRIBUTE_JOINT_WEIGHT].map(|a| a.id);
    let Ok(all) = m.try_attributes() else { return };
    let gone: Vec<_> = all.map(|(a, _)| a.id).filter(|a| !kept.contains(a)).collect();
    for a in gone {
        m.remove_attribute(a);
    }
    if m.has_morph_targets() {
        m.set_morph_targets(vec![]);
    }
    if !m.contains_attribute(Mesh::ATTRIBUTE_JOINT_INDEX) {
        m.remove_indices();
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
        // The range has a number of its own.
        note(&format!("course {} hole {}", l.order.course.wrapping_add(1), l.order.hole + 1), card);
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{mesh::Indices, render::render_resource::PrimitiveTopology};

    #[test]
    fn a_shape_on_the_card_keeps_what_the_game_reads() {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[1.0f32; 3]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
            .with_inserted_indices(Indices::U16(vec![0, 1, 2]));
        let person = m.clone().with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0f32, 0.0, 0.0, 0.0]; 3]);
        let mut person = person
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, bevy::mesh::VertexAttributeValues::Uint16x4(vec![[0; 4]; 3]));
        lighten(&mut m);
        lighten(&mut person);
        assert!(m.contains_attribute(Mesh::ATTRIBUTE_POSITION) && !m.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(m.indices().is_none() && person.indices().is_some());
        assert!(
            person.contains_attribute(Mesh::ATTRIBUTE_JOINT_INDEX) && person.contains_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
        );
        assert!([&m, &person].map(|m| m.asset_usage) == [RenderAssetUsages::MAIN_WORLD; 2]);
        // The size of the whole is still known when it is set up again.
        assert!(bevy::camera::primitives::MeshAabb::get_aabb(&m).is_some());
    }
}
