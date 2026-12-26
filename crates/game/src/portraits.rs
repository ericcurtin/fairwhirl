// SPDX-License-Identifier: Apache-2.0
//! The studio word `portraits`: photographs people with lights of its own for
//! `people/face`. `tools/people/portraits.sh` cuts the pictures to size.

use crate::{
    app::Book,
    camera::Eye,
    people::{Actor, Who, sitter},
    pipes::Pipes,
    studio::Args,
    world::kit::{Kit, Person},
};
use bevy::{
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    gltf::Gltf,
    light::CascadeShadowConfigBuilder,
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use fairwhirl_content::golfers::SwingStyle;
use std::collections::BTreeSet;

/// Pixels of a picture before it is cut.
const SIZE: u32 = 2048;
/// Metres from the lens to the face, and how much is seen there.
const FAR: f32 = 2.5;
const SEEN: f32 = 1.1;
/// High above the course, below the booth of the game itself.
const UP: f32 = 4500.0;

/// Who is still to come. The script goes on when it is gone.
#[derive(Resource)]
pub struct Sitting {
    named: Vec<String>,
    left: Option<Vec<(String, SwingStyle)>>,
    /// Frames everything was ready for.
    still: u32,
}

impl Sitting {
    pub fn new(named: &[&str]) -> Self {
        Self { named: named.iter().map(|s| s.to_string()).collect(), left: None, still: 0 }
    }
    /// People the game knows, and models of golfers it will know.
    fn list(&self, book: &Book) -> Vec<(String, SwingStyle)> {
        let mut all: BTreeSet<String> = self.named.iter().cloned().collect();
        if all.is_empty() {
            let own =
                book.golfers.iter().flat_map(|g| g.outfits.iter().map(|o| &o.model).chain(g.friends.iter().map(|f| &f.model)));
            all.extend(own.cloned().chain(book.golfers.iter().map(|g| g.worn(0).to_string())));
            let models = crate::bundle::list("people", ".glb");
            let models = models.iter().map(|f| f.trim_start_matches("people/").trim_end_matches(".glb"));
            all.extend(models.filter(|m| !m.ends_with("_v2")).map(String::from));
        }
        let style = |m: &str| book.golfers.iter().find(|g| m.starts_with(&g.id)).map_or(SwingStyle::Smooth, |g| g.style);
        all.into_iter().rev().map(|m| (m.clone(), style(&m))).collect()
    }
}

#[derive(Component)]
pub struct Prop;

/// Turns light so that it comes from `around` degrees right of the lens and `up` degrees above it.
fn from(around: f32, up: f32) -> Transform {
    let (a, e) = (around.to_radians(), up.to_radians());
    Transform::default().looking_to(-Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()), Vec3::Y)
}

pub fn take(
    mut commands: Commands,
    mut s: ResMut<Sitting>,
    (book, args, pipes): (Res<Book>, Res<Args>, Res<Pipes>),
    (kit, server, gltfs): (Res<Kit>, Res<AssetServer>, Res<Assets<Gltf>>),
    mut images: ResMut<Assets<Image>>,
    props: Query<Entity, With<Prop>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), (Without<Prop>, Without<Camera3d>)>,
    eye: Query<(&Exposure, &EnvironmentMapLight), (With<Eye>, With<crate::world::sky::Lit>)>,
    bones: Query<(&Name, &GlobalTransform)>,
    mut camera: Query<(&mut Transform, &RenderTarget), (With<Prop>, With<Camera3d>)>,
) {
    let Ok((exposure, sky)) = eye.single() else { return };
    if s.left.is_none() {
        s.left = Some(s.list(&book));
    }
    let Some((id, style)) = s.left.as_ref().and_then(|l| l.last()).cloned() else {
        commands.remove_resource::<Sitting>();
        return;
    };
    if props.is_empty() {
        let model = match kit.person(&server, &gltfs, &id) {
            Person::Here(m) => m,
            Person::Coming => return,
            Person::Unknown => {
                error!("no model for {id}");
                s.left.as_mut().map(Vec::pop);
                return;
            }
        };
        // The body turns towards the key light.
        let stands = sitter::turned(&id);
        let side = if stands.y < 0.0 { -1.0 } else { 1.0 };
        for (mut l, mut t) in &mut sun {
            (l.color, l.illuminance) = (Color::linear_rgb(1.0, 0.95, 0.89), 9800.0);
            *t = from(42.0 * side, 24.0);
        }
        let rim = DirectionalLight { color: Color::linear_rgb(0.86, 0.94, 1.0), illuminance: 19000.0, ..default() };
        commands.spawn((Prop, rim, from(-142.0 * side, 26.0), CascadeShadowConfigBuilder::default().build()));
        let mut img = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);
        img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let img = images.add(img);
        let at = Transform::from_xyz(0.0, UP, 0.0).with_rotation(stands);
        commands.spawn((Prop, Actor::new(Who::Model, &id, style), WorldAssetRoot(model), at, Visibility::Hidden));
        let fov = 2.0 * (SEEN * 0.5 / FAR).atan();
        commands.spawn((
            Prop,
            Camera3d::default(),
            Hdr,
            Camera { order: -2, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(img.into()),
            Projection::Perspective(PerspectiveProjection { fov, near: 0.1, far: 6.0, ..default() }),
            Transform::from_xyz(0.0, UP + 1.6, FAR),
            *exposure,
            Tonemapping::KhronosPbrNeutral,
            EnvironmentMapLight { intensity: sky.intensity * 0.55, ..sky.clone() },
            AmbientLight { color: Color::srgb(0.95, 0.96, 1.0), brightness: 900.0, ..default() },
            Msaa::Sample4,
        ));
        s.still = 0;
        return;
    }
    let Ok((mut c, target)) = camera.single_mut() else { return };
    let head = bones.iter().find(|(n, t)| n.as_str() == "head" && (UP..UP + 5.0).contains(&t.translation().y));
    let Some((_, head)) = head else { return };
    // The face is always in the middle, cutting is left to the script.
    let at = head.translation() + Vec3::Y * 0.085;
    *c = Transform::from_translation(at + Vec3::new(0.0, 0.03, 1.0).normalize() * FAR).looking_at(at, Vec3::Y);
    if pipes.waiting() == 0 {
        s.still += 1;
    }
    // Hair has come to rest by then.
    if s.still == 90 {
        let file = format!("{}/{id}.png", args.out);
        info!("portrait of {id}");
        commands.spawn(Screenshot(target.clone())).observe(
            move |e: On<ScreenshotCaptured>, mut commands: Commands, mut s: ResMut<Sitting>, props: Query<Entity, With<Prop>>| {
                match e.image.clone().try_into_dynamic().map(|i| i.save(&file)) {
                    Ok(Ok(())) => {}
                    _ => error!("{file} cannot be written"),
                }
                props.iter().for_each(|p| commands.entity(p).try_despawn());
                s.left.as_mut().map(Vec::pop);
            },
        );
    }
}
