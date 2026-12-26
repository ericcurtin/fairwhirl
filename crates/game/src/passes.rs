// SPDX-License-Identifier: Apache-2.0
//! Fewer passes for phones. Their graphics cards draw small tiles in memory of their own, and every
//! pass that ends or begins moves a whole picture to or from the slow memory. So everything in the
//! world is drawn in one pass that only keeps the finished picture, and the interface goes straight
//! to the screen.

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader,
        core_3d::{AlphaMask3d, Opaque3d, Transparent3d, main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::Core2d,
        tonemapping::tonemapping,
        upscaling::upscaling,
    },
    ecs::{
        schedule::{ScheduleCleanupPolicy, ScheduleLabel},
        system::SystemParam,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::{CameraRenderGraph, ExtractedCamera, NormalizedRenderTargetExt},
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState,
            ColorWrites, FragmentState, PipelineCache, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages, StoreOp,
            TextureFormat, TextureSampleType,
            binding_types::{texture_2d, uniform_buffer},
        },
        renderer::{CurrentView, RenderContext, RenderDevice, ViewQuery},
        settings::WgpuFeatures,
        sync_world::MainEntity,
        texture::{GpuImage, ManualTextureViews},
        view::{
            ExtractedView, ExtractedWindow, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms,
        },
    },
    shader::ShaderDefVal,
    ui_render::{TransparentUi, UiCameraView, UiViewTarget},
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether colours in the world take 16 bits each on phones too.
pub static WIDE: AtomicBool = AtomicBool::new(false);

/// A camera whose picture is shown by another one, with nothing on it but the world. Its last two
/// steps, from bright colours to those of a screen and to its place, are one here.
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
    embedded_asset!(app, "shaders/finish.wesl");
    app.add_plugins(ExtractComponentPlugin::<Straight>::default());
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    let world = r.world_mut();
    world.schedule_scope(Core3d, |world, s| {
        for gone in [
            s.remove_systems_in_set(main_opaque_pass_3d, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
            s.remove_systems_in_set(main_transparent_pass_3d, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
            s.remove_systems_in_set(tonemapping, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
            s.remove_systems_in_set(upscaling, world, ScheduleCleanupPolicy::RemoveSystemsOnly),
        ] {
            if let Err(e) = gone {
                error!("the world is drawn twice: {e}");
            }
        }
    });
    let last = (
        tonemapping.in_set(Core3dSystems::PostProcess).run_if(not(straight)),
        upscaling.after(Core3dSystems::PostProcess).run_if(not(straight)),
        finish.after(Core3dSystems::PostProcess).run_if(straight),
    );
    r.add_systems(RenderStartup, prepare)
        .add_systems(Core3d, (whole.in_set(Core3dSystems::MainPass), last))
        .init_schedule(Flat)
        .add_systems(Flat, screen)
        .add_systems(Render, formats.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets));
}

#[derive(SystemParam)]
struct Targets<'w, 's> {
    windows: Query<'w, 's, (MainEntity, &'static ExtractedWindow)>,
    images: Res<'w, RenderAssets<GpuImage>>,
    manual: Res<'w, ManualTextureViews>,
}

/// Small numbers for bright colours, and for the interface those of the screen itself.
fn formats(
    device: Res<RenderDevice>,
    targets: Targets,
    cameras: Query<(Entity, &ExtractedCamera)>,
    interface: Query<(Entity, &UiViewTarget)>,
    mut views: Query<&mut ExtractedView>,
) {
    let small = device.features().contains(WgpuFeatures::RG11B10UFLOAT_RENDERABLE) && !WIDE.load(Ordering::Relaxed);
    for (e, camera) in &cameras {
        let format = if camera.schedule == Flat.intern() {
            camera.target.as_ref().and_then(|t| t.get_texture_view_format(&targets.windows, &targets.images, &targets.manual))
        } else {
            // They have no place for a background that is not there.
            let solid = !matches!(camera.clear_color, ClearColorConfig::Custom(c) if c.alpha() < 1.0);
            (camera.hdr && small && solid).then_some(TextureFormat::Rg11b10Ufloat)
        };
        let Some(format) = format else { continue };
        for e in interface.iter().filter(|(_, of)| of.0 == e).map(|(e, _)| e).chain([e]) {
            if let Ok(mut v) = views.get_mut(e) {
                v.target_format = format;
            }
        }
    }
}

/// Everything in the world. Nobody needs the depth afterwards, nor the samples of the edges.
fn whole(
    world: &World,
    view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    solid: Res<ViewBinnedRenderPhases<Opaque3d>>,
    holes: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    clear: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, view, target, depth) = view.into_inner();
    let id = &view.retained_view_entity;
    let (Some(solid), Some(holes), Some(clear)) = (solid.get(id), holes.get(id), clear.get(id)) else { return };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut colour = target.get_color_attachment();
    if colour.resolve_target.is_some() {
        colour.ops.store = StoreOp::Discard;
    }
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
}

fn straight(view: Res<CurrentView>, all: Query<(), With<Straight>>) -> bool {
    all.contains(view.0)
}

#[derive(Resource)]
struct Finish {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedRenderPipelineId,
}

fn prepare(mut commands: Commands, full: Res<FullscreenShader>, files: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "finish",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (uniform_buffer::<ViewUniform>(true), texture_2d(TextureSampleType::Float { filterable: false })),
        ),
    );
    let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("finish".into()),
        layout: vec![layout.clone()],
        vertex: full.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: load_embedded_asset!(files.as_ref(), "shaders/finish.wesl"),
            // The same as in `camera.rs`. The curve needs no tables, whose places must be known though.
            shader_defs: vec![
                "TONEMAP_METHOD_PBR_NEUTRAL".into(),
                "SECTIONAL_COLOR_GRADING".into(),
                ShaderDefVal::UInt("TONEMAPPING_LUT_TEXTURE_BINDING_INDEX".into(), 3),
                ShaderDefVal::UInt("TONEMAPPING_LUT_SAMPLER_BINDING_INDEX".into(), 4),
            ],
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Finish { layout, pipeline });
}

fn finish(
    view: ViewQuery<(&ViewTarget, &ViewUniformOffset)>,
    uniforms: Res<ViewUniforms>,
    how: Res<Finish>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, offset) = view.into_inner();
    let (Some(pipeline), Some(uniforms)) = (cache.get_render_pipeline(how.pipeline), uniforms.uniforms.binding()) else { return };
    let Some(colour) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
    let group = ctx.render_device().create_bind_group(
        "finish",
        &cache.get_bind_group_layout(&how.layout),
        &BindGroupEntries::sequential((uniforms, target.main_texture_view())),
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("finish"),
        color_attachments: &[Some(colour)],
        ..default()
    });
    let span = diagnostics.pass_span(&mut pass, "finish");
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[offset.offset]);
    pass.draw(0..3, 0..1);
    span.end(&mut pass);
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
}
