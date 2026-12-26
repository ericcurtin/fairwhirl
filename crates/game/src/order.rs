// SPDX-License-Identifier: Apache-2.0
//! Draws what is near first, so that little is shaded which something nearer hides. Weak graphics
//! cards have no time for a depth picture before the real one, which does the same on others.

use bevy::{
    core_pipeline::core_3d::{AlphaMask3d, Opaque3d},
    pbr::RenderMeshInstances,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        batching::sort_binned_render_phase,
        render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases},
        sync_world::MainEntity,
        view::ExtractedView,
    },
};
use std::collections::HashMap;

/// For things whose own place says little about how near they are.
#[derive(Component, Clone, Copy)]
pub enum Order {
    /// Their middle in the world.
    Middle(Vec3),
    /// Their middle too, but behind everything that has none of these.
    Wood(Vec3),
    /// They lie behind everything else, and behind smaller numbers.
    Behind(u8),
}

/// The entities with [`Order`] in the world that is drawn.
#[derive(Resource, Default)]
struct Known(HashMap<Entity, Order>);

/// Only for phones: elsewhere the graphics card sorts, or a depth picture comes first.
pub fn near_first(app: &mut App) {
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.init_resource::<Known>().add_systems(ExtractSchedule, known).add_systems(
            Render,
            (
                sort::<Opaque3d>.after(sort_binned_render_phase::<Opaque3d>),
                sort::<AlphaMask3d>.after(sort_binned_render_phase::<AlphaMask3d>),
            )
                .in_set(RenderSystems::PhaseSort),
        );
    }
}

fn known(mut known: ResMut<Known>, all: Extract<Query<(Entity, &Order)>>) {
    known.0.clear();
    known.0.extend(all.iter().map(|(e, o)| (e, *o)));
}

/// Things that share a material stay together, as every change of it costs time.
fn sort<T: BinnedPhaseItem>(
    mut phases: ResMut<ViewBinnedRenderPhases<T>>,
    views: Query<&ExtractedView>,
    meshes: Res<RenderMeshInstances>,
    known: Res<Known>,
) {
    let RenderMeshInstances::CpuBuilding(meshes) = &*meshes else { return };
    for view in &views {
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else { continue };
        let eye = view.world_from_view.translation();
        let away = |e: &MainEntity| match (known.0.get(&e.id()), meshes.get(e)) {
            (Some(Order::Behind(n)), _) => 1e12 * (*n as f32 + 1.0),
            (Some(Order::Middle(p)), _) => p.distance_squared(eye),
            (Some(Order::Wood(p)), _) => 1e10 + p.distance_squared(eye),
            (None, Some(m)) => m.transforms.world_from_local.translation.distance_squared(eye),
            _ => 1e11,
        };
        let mut groups = HashMap::new();
        let mut bins = HashMap::new();
        for (key, bin) in &phase.batchable_meshes {
            let d = bin.entities().keys().map(away).fold(f32::MAX, f32::min);
            let g = groups.entry(key.0.clone()).or_insert(d);
            *g = g.min(d);
            bins.insert(key.clone(), d);
        }
        phase.batchable_meshes.sort_by(|a, _, b, _| {
            groups[&a.0].total_cmp(&groups[&b.0]).then_with(|| a.0.cmp(&b.0)).then_with(|| bins[a].total_cmp(&bins[b]))
        });
    }
}
