// SPDX-License-Identifier: Apache-2.0
//! Another quality needs other cameras, other shaders and the whole hole once more. The last
//! picture of the world stays on the screen, under the interface, until all of that is there.

use crate::{
    camera::{self, Eye, Picture, Small},
    pipes::Pipes,
    quality::Quality,
    world::{Loaded, Whole},
};
use bevy::{
    camera::{Hdr, RenderTarget, visibility::RenderLayers},
    core_pipeline::{Core3d, Core3dSystems, tonemapping::Tonemapping},
    prelude::*,
    render::{
        RenderApp,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::TextureFormat,
        renderer::{RenderContext, ViewQuery},
        texture::GpuImage,
        view::ViewTarget,
    },
    ui_render::ui_pass,
};

/// The change from one quality to the next.
#[derive(Resource, Default)]
pub struct Change {
    want: Option<Quality>,
    /// Pieces of an interface that nobody sees. They make its shaders ready for the new cameras.
    tried: Vec<Entity>,
    picture: Option<Handle<Picture>>,
    shown: Option<Entity>,
    time: f32,
    frames: u32,
}

impl Change {
    pub fn ask(&mut self, new: Quality, now: &Quality) {
        self.want = (!new.same(now)).then_some(new);
    }
    /// What the quality is or soon will be.
    pub fn next<'a>(&'a self, now: &'a Quality) -> &'a Quality {
        self.want.as_ref().unwrap_or(now)
    }
    /// The old quality is still in use.
    pub fn waits(&self) -> bool {
        self.want.is_some()
    }
    /// The new world is not on the screen yet.
    pub fn busy(&self) -> bool {
        self.waits() || self.shown.is_some()
    }
    fn wait(&mut self, dt: f32, ready: bool) {
        self.time += dt;
        self.frames = if ready { self.frames + 1 } else { 0 };
    }
    fn turn(&mut self) {
        (self.time, self.frames) = (0.0, 0);
    }
}

/// Takes a copy of every picture of this camera, without the interface.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
struct Keep(Handle<Image>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Change>().add_plugins(ExtractComponentPlugin::<Keep>::default());
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.add_systems(Core3d, copy.after(Core3dSystems::PostProcess).before(ui_pass));
    }
}

fn copy(view: ViewQuery<(&ViewTarget, &Keep)>, images: Res<RenderAssets<GpuImage>>, mut ctx: RenderContext) {
    let (from, keep) = view.into_inner();
    let (from, Some(to)) = (from.main_texture(), images.get(&keep.0)) else { return };
    if from.format() == to.texture.format() && from.size() == to.texture.size() {
        ctx.command_encoder().copy_texture_to_texture(from.as_image_copy(), to.texture.as_image_copy(), from.size());
    }
}

/// Seconds after which nobody waits any longer: for the shaders of the interface, for the world.
const LIMIT: [f32; 2] = [3.0, 20.0];

pub fn change(
    mut commands: Commands,
    mut c: ResMut<Change>,
    mut q: ResMut<Quality>,
    eye: Query<(Entity, &Camera, Option<&Small>, Has<Hdr>), With<Eye>>,
    loaded: Option<Res<Loaded>>,
    whole: Whole,
    pipes: Res<Pipes>,
    time: Res<Time<Real>>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: ResMut<Assets<Picture>>,
) {
    let c = &mut *c;
    if c.want.is_none() && !c.tried.is_empty() {
        // Taken back.
        c.tried.drain(..).for_each(|e| commands.entity(e).despawn());
        c.picture = None;
        eye.iter().for_each(|e| _ = commands.entity(e.0).remove::<Keep>());
    }
    if c.want.is_some() {
        if let (Ok((e, camera, small, bright)), Some(_)) = (eye.single(), &loaded) {
            if c.tried.is_empty() {
                c.turn();
                // Two changes in a row: the world of the first one was never seen whole.
                if c.shown.is_none() {
                    let of = small.map(|s| s.0.clone()).or_else(|| {
                        let size = camera.physical_target_size()?;
                        let format = if bright { TextureFormat::Rgba16Float } else { TextureFormat::Rgba8UnormSrgb };
                        let mut i = Image::new_target_texture(size.x, size.y, format, None);
                        (i.data, i.copy_on_resize) = (None, false);
                        i.sampler = bevy::image::ImageSampler::linear();
                        let i = images.add(i);
                        commands.entity(e).insert(Keep(i.clone()));
                        Some(i)
                    });
                    c.picture = of.map(|of| pictures.add(Picture::new(of)));
                }
                c.tried = [true, false].into_iter().flat_map(|b| try_out(&mut commands, &mut images, &mut pictures, b)).collect();
                return;
            }
            c.wait(time.delta_secs(), pipes.waiting() == 0);
            if c.frames < 4 && c.time < LIMIT[0] {
                return;
            }
        }
        c.tried.drain(..).for_each(|e| commands.entity(e).despawn());
        if let Some(p) = c.picture.take() {
            c.shown = Some(commands.spawn((camera::full(p), GlobalZIndex(i32::MIN + 1), Pickable::IGNORE)).id());
        }
        c.turn();
        if let Some(new) = c.want.take() {
            *q = new;
        }
    } else if let Some(e) = c.shown {
        c.wait(time.delta_secs(), whole.ready());
        if c.frames > 5 || c.time > LIMIT[1] {
            c.shown = None;
            commands.entity(e).despawn();
        }
    }
}

/// Everything the interface is made of, once, on a tiny picture that is shown nowhere.
fn try_out(commands: &mut Commands, images: &mut Assets<Image>, pictures: &mut Assets<Picture>, bright: bool) -> [Entity; 2] {
    let any = images.add(Image::default());
    let to = images.add(Image::new_target_texture(16, 16, TextureFormat::Rgba8UnormSrgb, None));
    let mut camera = commands.spawn((
        Camera2d,
        Camera { order: -9, ..default() },
        RenderTarget::Image(to.into()),
        RenderLayers::none(),
        Msaa::Off,
        Tonemapping::None,
    ));
    if bright {
        camera.insert(Hdr);
    }
    let camera = camera.id();
    let stop = |c: Color| ColorStop::auto(c);
    let slope = LinearGradient::new(LinearGradient::TO_BOTTOM, vec![stop(Color::WHITE), stop(Color::BLACK)]);
    let node = || Node { width: px(8), height: px(8), border: px(1).all(), ..default() };
    let mut root = commands.spawn((UiTargetCamera(camera), Node { width: px(16), height: px(16), ..default() }));
    root.with_children(|p| {
        p.spawn((
            node(),
            BackgroundColor(Color::WHITE),
            BorderColor::all(Color::BLACK),
            BoxShadow::new(Color::BLACK, px(1), px(1), px(1), px(1)),
        ));
        p.spawn((node(), BackgroundGradient(vec![Gradient::Linear(slope)])));
        p.spawn((node(), MaterialNode(pictures.add(Picture::new(any)))));
    });
    [root.id(), camera]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::Tier;

    #[test]
    fn a_change_can_be_taken_back() {
        let (now, mut c) = (Quality::new(Tier::High), Change::default());
        c.ask(Quality::new(Tier::Medium), &now);
        assert!(c.busy() && c.next(&now).tier == Tier::Medium);
        c.ask(Quality::new(Tier::High), &now);
        assert!(!c.busy() && c.next(&now).tier == Tier::High);
    }
}
