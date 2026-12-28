// SPDX-License-Identifier: Apache-2.0
//! Fewer passes for phones. Their graphics cards draw small tiles in memory of their own, and every
//! pass that ends or begins moves a whole picture to or from the slow memory. So everything in the
//! world is drawn in one pass that only keeps the finished picture, and the interface goes straight
//! to the screen.

use bevy::{
    core_pipeline::{
        Core3d, Core3dSystems,
        core_2d::{Opaque2d, prepare_core_2d_depth_textures},
        core_3d::{AlphaMask3d, Opaque3d, Transparent3d, main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::Core2d,
        upscaling::upscaling,
    },
    ecs::{
        schedule::{ScheduleCleanupPolicy, ScheduleLabel},
        system::SystemParam,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        camera::{CameraRenderGraph, ExtractedCamera, NormalizedRenderTargetExt},
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{CurrentView, RenderContext, ViewQuery},
        sync_world::MainEntity,
        texture::{GpuImage, ManualTextureViews},
        view::{ExtractedView, ExtractedWindow, ViewDepthStencilTexture, ViewTarget},
    },
    ui_render::{TransparentUi, UiCameraView, UiViewTarget},
};

/// A camera with finished colours and nothing but the world on it, so its picture goes where it
/// belongs at once.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Straight;

/// What a camera does that only shows the interface.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct Flat;

/// The way of drawing for the camera of the interface.
pub fn flat() -> CameraRenderGraph {
    if crate::bundle::lean() { CameraRenderGraph::new(Flat) } else { CameraRenderGraph::new(Core2d) }
}

pub fn few(app: &mut App) {
    app.add_plugins(ExtractComponentPlugin::<Straight>::default());
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.world_mut().schedule_scope(Core3d, |world, s| {
        for gone in [
            s.remove_systems_in_set(main_opaque_pass_3d, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
            s.remove_systems_in_set(main_transparent_pass_3d, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
            s.remove_systems_in_set(upscaling, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
        ] {
            if let Err(e) = gone {
                error!("the world is drawn twice: {e}");
            }
        }
    });
    r.add_systems(
        Core3d,
        (whole.in_set(Core3dSystems::MainPass), upscaling.after(Core3dSystems::PostProcess).run_if(not(straight))),
    )
    .init_schedule(Flat)
    .add_systems(Flat, screen)
    .add_systems(
        Render,
        (
            formats.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets),
            no_depth.in_set(RenderSystems::PrepareResources).before(prepare_core_2d_depth_textures),
        ),
    );
}

fn straight(view: Res<CurrentView>, all: Query<(), With<Straight>>) -> bool {
    all.contains(view.0)
}

#[derive(SystemParam)]
struct Targets<'w, 's> {
    windows: Query<'w, 's, (MainEntity, &'static ExtractedWindow)>,
    images: Res<'w, RenderAssets<GpuImage>>,
    manual: Res<'w, ManualTextureViews>,
}

/// Some screens have red and blue the other way round. The interface is made for the one it goes to.
fn formats(
    targets: Targets,
    cameras: Query<(Entity, &ExtractedCamera)>,
    interface: Query<(Entity, &UiViewTarget)>,
    mut views: Query<&mut ExtractedView>,
) {
    for (e, camera) in cameras.iter().filter(|(_, c)| c.schedule == Flat.intern()) {
        let format =
            camera.target.as_ref().and_then(|t| t.get_texture_view_format(&targets.windows, &targets.images, &targets.manual));
        let Some(format) = format else { continue };
        for e in interface.iter().filter(|(_, of)| of.0 == e).map(|(e, _)| e).chain([e]) {
            if let Ok(mut v) = views.get_mut(e) {
                v.target_format = format;
            }
        }
    }
}

/// The interface has no depth. Bevy makes a picture for it, as large as the screen, for every flat camera with a
/// list of flat things.
fn no_depth(cameras: Query<(&ExtractedCamera, &ExtractedView)>, mut lists: ResMut<ViewBinnedRenderPhases<Opaque2d>>) {
    for (_, view) in cameras.iter().filter(|(c, _)| c.schedule == Flat.intern()) {
        lists.remove(&view.retained_view_entity);
    }
}

/// Everything in the world. Nobody needs the depth afterwards, nor the samples of the edges.
fn whole(
    world: &World,
    view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture, Has<Straight>)>,
    solid: Res<ViewBinnedRenderPhases<Opaque3d>>,
    holes: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    clear: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, view, target, depth, straight) = view.into_inner();
    let id = &view.retained_view_entity;
    let (Some(solid), Some(holes), Some(clear)) = (solid.get(id), holes.get(id), clear.get(id)) else { return };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut colour = target.get_color_attachment();
    if straight {
        // Its own picture has no size.
        let Some(out) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
        match &mut colour.resolve_target {
            Some(to) => *to = out.view,
            None => colour = out,
        }
    }
    if colour.resolve_target.is_some() {
        colour.ops.store = StoreOp::Discard;
    }
    // The cards of phones only tell the time between passes.
    let time = diagnostics.time_span(ctx.command_encoder(), "whole world");
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("world"),
        color_attachments: &[Some(colour)],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Discard)),
        ..default()
    });
    let span = diagnostics.pass_span(&mut pass, "world");
    if let Some(v) = &camera.viewport {
        pass.set_camera_viewport(v);
    }
    let mut done = Ok(());
    if !solid.is_empty() {
        done = done.and(solid.render(&mut pass, world, entity));
    }
    if !holes.is_empty() {
        done = done.and(holes.render(&mut pass, world, entity));
    }
    if !clear.items.is_empty() {
        done = done.and(clear.render(&mut pass, world, entity));
    }
    if let Err(e) = done {
        error!("the world: {e:?}");
    }
    span.end(&mut pass);
    drop(pass);
    time.end(ctx.command_encoder());
}

/// The interface, on the screen itself.
fn screen(
    world: &World,
    view: ViewQuery<(&UiCameraView, &ViewTarget)>,
    views: Query<&ExtractedView>,
    phases: Res<ViewSortedRenderPhases<TransparentUi>>,
    mut ctx: RenderContext,
) {
    let (UiCameraView(entity), target) = view.into_inner();
    let Ok(view) = views.get(*entity) else { return };
    let Some(phase) = phases.get(&view.retained_view_entity) else { return };
    // The first picture may come before the screen has said what it takes.
    if target.out_texture_view_format() != Some(view.target_format) {
        return;
    }
    let Some(colour) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let time = diagnostics.time_span(ctx.command_encoder(), "whole screen");
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("screen"),
        color_attachments: &[Some(colour)],
        ..default()
    });
    let span = diagnostics.pass_span(&mut pass, "screen");
    if let Err(e) = phase.render(&mut pass, world, *entity) {
        error!("the interface: {e:?}");
    }
    span.end(&mut pass);
    drop(pass);
    time.end(ctx.command_encoder());
}
