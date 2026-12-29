// SPDX-License-Identifier: Apache-2.0
use crate::{
    quality::Quality,
    world::water::{MAIN_ONLY, MIRRORED},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::{CameraProjection, Exposure, Hdr, ImageRenderTarget, RenderTarget, ShadowLodOrigin, visibility::RenderLayers},
    core_pipeline::{
        prepass::DepthPrepass,
        tonemapping::{DebandDither, Tonemapping},
    },
    light::{ShadowFilteringMethod, cluster::ClusterConfig},
    math::Vec3A,
    pbr::ScreenSpaceAmbientOcclusion,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::{AsBindGroup, RenderPipelineDescriptor, TextureFormat, TextureUsages},
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection, Slim},
    },
    shader::ShaderRef,
};

/// The camera the player looks through.
#[derive(Component)]
pub struct Eye;

/// The camera that draws the interface. It is the eye too, unless the 3D
/// picture is smaller than the screen.
#[derive(Component)]
pub struct Front;

/// The smaller 3D picture.
#[derive(Component)]
pub struct Small(pub Handle<Image>);

/// The smaller 3D picture on the screen.
#[derive(AsBindGroup, Asset, TypePath, Clone)]
pub struct Picture {
    #[texture(0)]
    #[sampler(1)]
    of: Handle<Image>,
}

impl Picture {
    pub fn new(of: Handle<Image>) -> Self {
        Self { of }
    }
    /// To be called when the picture has got another size: the engine keeps the old one otherwise.
    pub fn renew(&mut self, small: &Small) {
        self.of = small.0.clone();
    }
}

impl UiMaterial for Picture {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/picture.wesl".into()
    }
    fn specialize(d: &mut RenderPipelineDescriptor, _: UiMaterialKey<Self>) {
        // Nothing lies behind it.
        d.fragment.iter_mut().flat_map(|f| &mut f.targets).flatten().for_each(|t| t.blend = None);
    }
}

/// Fills the screen with it.
pub fn full(p: Handle<Picture>) -> impl Bundle {
    let node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    (MaterialNode(p), node)
}

/// Sees the world from below the sea for reflections.
#[derive(Component)]
pub struct Mirror;

#[derive(Resource)]
pub struct MirrorPicture(pub Handle<Image>);

pub const FOV: f32 = 0.82;

/// A picture that only the graphics card draws and reads. It has no bytes here: they would be sent whenever the
/// size changes, and on a phone that takes several frames in which nothing can be drawn.
pub fn canvas(size: UVec2, format: TextureFormat) -> Image {
    let mut i = Image::new_target_texture(size.x, size.y, format, None);
    (i.data, i.copy_on_resize) = (None, false);
    i.sampler = bevy::image::ImageSampler::linear();
    i
}

pub fn edges(samples: u32) -> Msaa {
    match samples {
        4 => Msaa::Sample4,
        2 => Msaa::Sample2,
        _ => Msaa::Off,
    }
}

pub fn shade(soft: bool) -> ShadowFilteringMethod {
    if soft { ShadowFilteringMethod::Gaussian } else { ShadowFilteringMethod::Hardware2x2 }
}

/// Makes the cameras. Without a target the picture goes to the window.
pub fn spawn(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    pictures: &mut Assets<Picture>,
    q: &Quality,
    target: Option<ImageRenderTarget>,
    size: UVec2,
) {
    let lens = Projection::Perspective(PerspectiveProjection { fov: FOV, near: 0.08, far: 20000.0, ..default() });
    let exposure = Exposure { ev100: 11.35 };
    let dark = crate::world::sky::dark(images);
    let eye_id = commands
        .spawn((
            Eye,
            ShadowLodOrigin,
            Camera3d::default(),
            lens.clone(),
            Transform::from_xyz(0.0, 20.0, 5.0),
            exposure,
            Tonemapping::KhronosPbrNeutral,
            ColorGrading {
                global: ColorGradingGlobal { exposure: 0.0, post_saturation: 1.04, ..default() },
                shadows: ColorGradingSection { contrast: 1.0, ..default() },
                midtones: ColorGradingSection { contrast: 1.04, ..default() },
                highlights: ColorGradingSection::default(),
            },
            shade(q.soft),
            dark.clone(),
            RenderLayers::from_layers(&[0, MAIN_ONLY]),
            edges(q.msaa),
        ))
        .id();
    let mut eye = commands.entity(eye_id);
    if crate::bundle::lean() {
        // There is one lamp at most, and working out which part of the view it reaches costs more than it saves.
        eye.insert(ClusterConfig::Single);
        // One pass draws the world, see `passes`, and nobody needs the depth or the samples of the edges
        // afterwards: they stay in the small memory inside the graphics card of a phone.
        let passing = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TRANSIENT_ATTACHMENT;
        eye.insert((Camera3d { depth_texture_usages: passing.into(), ..default() }, Slim { passing: true, ..default() }));
    }
    // Bright colours need a picture of their own, and steps that phones can do without.
    let plain = crate::bundle::lean() && !(q.bloom || q.ao || q.mirror > 0.0);
    if plain {
        eye.insert(DebandDither::Disabled);
    } else {
        eye.insert(Hdr);
    }
    let picture = q.picture(size);
    if picture == size {
        eye.insert((Front, IsDefaultUiCamera));
        if let Some(t) = target {
            eye.insert(RenderTarget::Image(t));
        }
    } else {
        let img = images.add(canvas(picture, TextureFormat::Rgba8UnormSrgb));
        eye.insert((RenderTarget::Image(img.clone().into()), Small(img.clone())));
        if plain {
            eye.insert((crate::passes::Straight, Slim { direct: true, passing: true }));
        }
        let mut front = commands.spawn((
            Front,
            IsDefaultUiCamera,
            Camera2d,
            crate::passes::flat(),
            Camera { order: 1, ..default() },
            Msaa::Off,
            Tonemapping::None,
        ));
        if let Some(t) = target {
            front.insert(RenderTarget::Image(t));
        }
        if crate::bundle::lean() {
            front.insert(Slim { direct: true, passing: false });
        }
        let front = front.id();
        commands.spawn((Front, UiTargetCamera(front), GlobalZIndex(i32::MIN), full(pictures.add(Picture::new(img)))));
    }
    let mut eye = commands.entity(eye_id);
    // Nothing is shaded that something nearer hides. The cards of phones do that by themselves.
    if !crate::bundle::lean() && !cfg!(target_os = "ios") {
        eye.insert(DepthPrepass);
    }
    if q.bloom {
        eye.insert(Bloom { intensity: 0.07, ..Bloom::NATURAL });
    }
    if q.ao && !crate::card::crowded() {
        eye.insert((ScreenSpaceAmbientOcclusion::default(), Fxaa::default()));
    }
    if q.mirror > 0.0 {
        let s = (size.as_vec2() * q.mirror).as_uvec2().max(UVec2::splat(64));
        let img = images.add(canvas(s, TextureFormat::Rgba16Float));
        commands.insert_resource(MirrorPicture(img.clone()));
        commands.spawn((
            Mirror,
            Camera3d::default(),
            Hdr,
            Camera { order: -1, invert_culling: true, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(img.into()),
            RenderLayers::layer(MIRRORED),
            lens,
            Transform::default(),
            exposure,
            Tonemapping::None,
            Msaa::Off,
            dark,
        ));
    }
}

/// A lens whose middle is not the middle of the picture: `shift` is how far to the right it is, as a share of the width.
/// Nothing is distorted, as with a slide projector that stands to one side.
#[derive(Clone, Debug)]
pub struct Shifted {
    pub lens: PerspectiveProjection,
    pub shift: f32,
}

impl CameraProjection for Shifted {
    fn get_clip_from_view(&self) -> Mat4 {
        let mut m = self.lens.get_clip_from_view();
        // The whole picture is 2 wide, and what is far away counts with its depth, which is negative.
        m.z_axis.x -= 2.0 * self.shift;
        m
    }
    fn get_clip_from_view_for_sub(&self, sub: &bevy::camera::SubCameraView) -> Mat4 {
        self.lens.get_clip_from_view_for_sub(sub)
    }
    fn update(&mut self, width: f32, height: f32) {
        self.lens.update(width, height);
    }
    fn far(&self) -> f32 {
        self.lens.far()
    }
    fn get_frustum_corners(&self, near: f32, far: f32) -> [Vec3A; 8] {
        let aside = 2.0 * self.shift * (self.lens.fov * 0.5).tan() * self.lens.aspect_ratio;
        self.lens.get_frustum_corners(near, far).map(|c| c - Vec3A::X * aside * c.z.abs())
    }
}

/// The lens of a camera of ours, shifted or not.
pub fn lens(p: &Projection) -> Option<&PerspectiveProjection> {
    match p {
        Projection::Perspective(l) => Some(l),
        Projection::Custom(c) => c.get::<Shifted>().map(|s| &s.lens),
        _ => None,
    }
}

/// Sets how far it opens and where its middle is.
pub fn set_lens(p: &mut Projection, fov: f32, shift: f32) {
    let Some(l) = lens(p) else { return };
    let l = PerspectiveProjection { fov, ..l.clone() };
    *p = if shift == 0.0 { Projection::Perspective(l) } else { Projection::custom(Shifted { lens: l, shift }) };
}

/// Keeps the mirror camera under the sea, looking up.
pub fn reflect(
    eye: Query<(&Transform, &Projection), (With<Eye>, Without<Mirror>)>,
    mut mirror: Query<(&mut Transform, &mut Projection, &mut Camera), With<Mirror>>,
    world: Option<Res<crate::world::Loaded>>,
) {
    let (Ok((e, lens)), Ok((mut m, mut l, mut c))) = (eye.single(), mirror.single_mut()) else { return };
    // It is on before there is a world, so that what it needs is ready early.
    c.is_active = world.is_none_or(|w| w.map.land.has_sea()) && e.translation.y > 0.0;
    *m = Transform::from_matrix(Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)) * e.to_matrix());
    *l = lens.clone();
    at_once(&mut c, &l);
}

/// The engine works out what a lens sees before the camera moves. A cut would show one picture from the new place through
/// the lens of the old one.
pub fn at_once(c: &mut Camera, lens: &Projection) {
    if c.sub_camera_view.is_none() {
        c.computed.clip_from_view = lens.get_clip_from_view();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is straight ahead stands where the player put it, nothing else changes its shape, and what is in the picture is
    /// neither left out nor without a shadow.
    #[test]
    fn a_shifted_lens_only_moves_the_picture() {
        let usual = PerspectiveProjection { fov: 0.82, aspect_ratio: 16.0 / 9.0, near: 0.08, far: 20000.0, ..default() };
        for shift in [-0.3f32, -0.1, 0.02, 0.3] {
            let mut p = Projection::Perspective(usual.clone());
            set_lens(&mut p, 0.82, shift);
            let m = p.get_clip_from_view();
            let old = usual.get_clip_from_view();
            for at in [Vec3::new(0.0, 0.0, -5.0), Vec3::new(3.0, 1.0, -9.0), Vec3::new(-40.0, 8.0, -300.0)] {
                let moved = m.project_point3(at) - old.project_point3(at);
                assert!((moved - Vec3::X * 2.0 * shift).length() < 1e-4, "{shift} {at}: {moved}");
            }
            // The corners for the shadows are those of the picture.
            let corners = p.get_frustum_corners(-1.0, -500.0);
            for (i, c) in corners.iter().enumerate() {
                let on = m.project_point3(Vec3::from(*c));
                let want = Vec2::new(if i % 4 < 2 { 1.0 } else { -1.0 }, if matches!(i % 4, 1 | 2) { 1.0 } else { -1.0 });
                assert!((on.xy() - want).length() < 1e-3, "{shift} {i}: {on}");
            }
            let seen = p.compute_frustum(&GlobalTransform::IDENTITY);
            for x in [-0.99f32, 0.0, 0.99] {
                let edge = m.inverse().project_point3(Vec3::new(x, 0.0, old.project_point3(Vec3::NEG_Z * 60.0).z));
                let ball = bevy::camera::primitives::Sphere { center: edge.into(), radius: 0.01 };
                assert!(seen.intersects_sphere(&ball, false), "{shift} {x}: {edge}");
            }
            set_lens(&mut p, 0.5, 0.0);
            assert!(matches!(&p, Projection::Perspective(l) if l.fov == 0.5));
        }
    }
}
