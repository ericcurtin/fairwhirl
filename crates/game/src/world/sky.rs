// SPDX-License-Identifier: Apache-2.0
use super::water::{MAIN_ONLY, MIRRORED};
use crate::quality::Quality;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    image::ImageSampler,
    light::{CascadeShadowConfigBuilder, Cascades, NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};
use fairwhirl_content::course::Sky as Kind;

/// Light and colour of one kind of weather.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    pub file: &'static str,
    /// Where the sun is in the panorama, degrees.
    pub sun: (f32, f32),
    /// Height used for the light, so evening shadows do not swallow the course.
    pub light: f32,
    pub sun_colour: [f32; 3],
    pub lux: f32,
    pub haze: [f32; 3],
    pub haze_reach: f32,
    pub sky: f32,
    pub fill: f32,
}

pub fn mood(kind: Kind) -> Mood {
    match kind {
        Kind::Day | Kind::Cloud | Kind::Grey | Kind::Dawn | Kind::Dusk | Kind::Storm | Kind::Haze => Mood {
            file: "day",
            sun: (214.3, 48.0),
            light: 44.0,
            sun_colour: [1.0, 0.95, 0.85],
            lux: 16500.0,
            haze: [0.40, 0.58, 0.82],
            haze_reach: 8500.0,
            sky: 1.0,
            fill: 1050.0,
        },
        Kind::Bright => Mood {
            file: "bright",
            sun: (215.0, 28.3),
            light: 36.0,
            sun_colour: [1.0, 0.94, 0.82],
            lux: 16500.0,
            haze: [0.42, 0.63, 0.84],
            haze_reach: 9500.0,
            sky: 0.98,
            fill: 1100.0,
        },
        Kind::Gold => Mood {
            file: "gold",
            sun: (220.6, 4.75),
            light: 25.0,
            sun_colour: [1.0, 0.79, 0.52],
            lux: 23000.0,
            haze: [0.74, 0.55, 0.36],
            haze_reach: 6000.0,
            sky: 1.0,
            fill: 1650.0,
        },
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub haze: LinearRgba,
    /// Turn (share of a circle), brightness.
    #[uniform(0)]
    pub look: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub pano: Handle<Image>,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/sky.wesl".into()
    }
    /// These are drawn after everything solid, so only the free part of the picture costs time.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.0)
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// The current mood and which way its sun shines in the world.
#[derive(Resource, Clone, Copy)]
pub struct Weather {
    pub mood: Mood,
    /// Share of a circle the panorama is turned by.
    pub turn: f32,
}

impl Weather {
    /// `sun_from` is the world heading of the sun, degrees right of the hole.
    pub fn new(kind: Kind, sun_from: f32) -> Self {
        let mood = mood(kind);
        Self { mood, turn: (mood.sun.0 - sun_from) / 360.0 - 0.5 }
    }
    pub fn to_sun(self) -> Vec3 {
        let a = (self.mood.sun.0 / 360.0 - 0.5 - self.turn) * std::f32::consts::TAU;
        let e = self.mood.light.to_radians();
        Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
    }
}

#[derive(Component)]
pub struct SkyDome;

/// The light that throws the shadows.
#[derive(Component)]
pub struct Shine;

/// What only the light sees: a shape without a size that always throws a shadow. When nothing else does, the
/// first pass of a picture is empty, and then it seems that the driver of a Mali takes the next one for it: that
/// starts with far too little memory and gets the rest in hundreds of small pieces, for which the picture waits
/// 50 ms (traces of 27 Dec 2026).
const UNSEEN: usize = 5;

pub fn spawn(
    commands: &mut Commands,
    parent: Entity,
    w: &Weather,
    q: &Quality,
    server: &AssetServer,
    meshes: &mut Assets<Mesh>,
    skies: &mut Assets<SkyMaterial>,
) {
    let low = if q.sky_small || crate::bundle::phone() { "_low" } else { "" };
    let [r, g, b] = w.mood.haze;
    let dome = skies.add(SkyMaterial {
        haze: LinearRgba::rgb(r, g, b),
        look: Vec4::new(w.turn, w.mood.sky, 0.0, 0.0),
        pano: server.load(format!("sky/{}{low}.jpg", w.mood.file)),
    });
    commands.spawn((
        SkyDome,
        crate::order::Order::Behind(9),
        Mesh3d(meshes.add(Sphere::new(9000.0).mesh().ico(4).unwrap_or_else(|_| Sphere::new(9000.0).into()))),
        MeshMaterial3d(dome),
        NotShadowCaster,
        NotShadowReceiver,
        NoFrustumCulling,
        RenderLayers::layer(MAIN_ONLY),
        Transform::default(),
        ChildOf(parent),
    ));
    let [r, g, b] = w.mood.sun_colour;
    let light = DirectionalLight {
        color: Color::linear_rgb(r, g, b),
        illuminance: w.mood.lux,
        shadow_maps_enabled: false,
        shadow_depth_bias: 0.03,
        shadow_normal_bias: 1.4,
        ..default()
    };
    let shines = Transform::default().looking_to(-w.to_sun(), Vec3::Y);
    // Nobody sees in the waves that the mirror picture has no shadows, and they would cost as much as all others.
    if q.mirror > 0.0 {
        commands.spawn((light, RenderLayers::layer(MIRRORED), shines, ChildOf(parent)));
    }
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: q.shadow_size > 0, ..light },
        CascadeShadowConfigBuilder {
            num_cascades: q.cascades,
            minimum_distance: 0.2,
            first_cascade_far_bound: 9.0,
            maximum_distance: q.shadow_reach,
            overlap_proportion: 0.18,
        }
        .build(),
        RenderLayers::from_layers(&[0, MAIN_ONLY, UNSEEN]),
        shines,
        Shine,
        ChildOf(parent),
    ));
}

/// The shape without a size stays when the holes change, so that it is always ready.
pub fn shadow(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut plain: ResMut<Assets<StandardMaterial>>) {
    let nothing = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 3])
        .with_inserted_indices(Indices::U16(vec![0, 1, 2]));
    commands.spawn((
        Mesh3d(meshes.add(nothing)),
        MeshMaterial3d(plain.add(StandardMaterial::default())),
        NoFrustumCulling,
        RenderLayers::layer(UNSEEN),
    ));
}

/// The dome follows the camera.
pub fn follow(cam: Query<&GlobalTransform, With<crate::camera::Eye>>, mut dome: Query<&mut Transform, With<SkyDome>>) {
    if let (Ok(c), Ok(mut d)) = (cam.single(), dome.single_mut()) {
        d.translation = c.translation();
    }
}

/// The engine works out shadows for every camera, also for the flat one of the interface: a box a thousand metres
/// wide, for which it looks at each thing of the course in every frame.
pub fn flat(solid: Query<(), With<Camera3d>>, mut all: Query<&mut Cascades>) {
    all.iter_mut().for_each(|mut c| c.cascades.retain(|view, _| solid.contains(*view)));
}

/// Works out the light of the sky for the cameras.
#[derive(Component)]
pub struct Glow;

/// A camera that sees by the light of this hole's sky.
#[derive(Component)]
pub struct Lit;

/// No light, for a camera before the first hole. The shaders are the same with it as with a sky.
pub fn dark(images: &mut Assets<Image>) -> EnvironmentMapLight {
    let mut img = Image::new_fill(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 6 },
        TextureDimension::D2,
        &[0; 8],
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    let img = images.add(img);
    EnvironmentMapLight { diffuse_map: img.clone(), specular_map: img, ..default() }
}

/// Turns the small light panorama into the cube map the engine wants.
pub fn light_cube(env: &Image, turn: f32) -> Option<Image> {
    const N: u32 = 64;
    let (w, h) = (env.width() as usize, env.height() as usize);
    let data = env.data.as_ref()?;
    let texel = |x: usize, y: usize| {
        let p = &data[(y.min(h - 1) * w + x % w) * 4..][..4];
        let k = 2f32.powi(p[3] as i32 - 136);
        Vec3::new(p[0] as f32 * k, p[1] as f32 * k, p[2] as f32 * k)
    };
    let mut out = Vec::with_capacity((N * N * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..N {
            for x in 0..N {
                let d = toward(face, x as usize, y as usize, N as usize).normalize();
                // Cube maps are left handed.
                let d = Vec3::new(d.x, d.y, -d.z);
                let a = (d.x.atan2(-d.z) / std::f32::consts::TAU + 0.5 + turn).rem_euclid(1.0);
                let e = 0.5 - d.y.clamp(-1.0, 1.0).asin() / std::f32::consts::PI;
                let (fx, fy) = (a * w as f32 - 0.5, (e * h as f32 - 0.5).max(0.0));
                let (x0, y0) = (fx.rem_euclid(w as f32) as usize, fy as usize);
                let (tx, ty) = (fx.rem_euclid(1.0), fy.fract());
                let c = texel(x0, y0)
                    .lerp(texel(x0 + 1, y0), tx)
                    .lerp(texel(x0, y0 + 1).lerp(texel(x0 + 1, y0 + 1), tx), ty)
                    .min(Vec3::splat(24.0));
                for v in [c.x, c.y, c.z, 1.0] {
                    out.extend(half::f16::from_f32(v).to_le_bytes());
                }
            }
        }
    }
    Some(cube(N, out))
}

/// Six square faces of numbers with half precision.
fn cube(n: u32, data: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d { width: n, height: n, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::linear();
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}

/// Where the middle of a texel of a cube map looks, not normalized.
fn toward(face: usize, x: usize, y: usize, n: usize) -> Vec3 {
    let [u, v] = [x, y].map(|i| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0);
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
}

/// The light that a dull surface gets from the whole sky, for every way it can face. The simplest
/// quality needs no more, and nine numbers for each colour hold it. The engine works out the same
/// with the graphics card, which takes a phone 24 ms in every frame.
pub fn dull_light(sky: Option<&Image>) -> Image {
    const N: usize = 16;
    let waves = |d: Vec3| {
        let (x, y, z) = (d.x, d.y, d.z);
        let first = [0.282095, 0.488603 * y, 0.488603 * z, 0.488603 * x, 1.092548 * x * y, 1.092548 * y * z];
        let last = [0.315392 * (3.0 * z * z - 1.0), 1.092548 * x * z, 0.546274 * (x * x - y * y)];
        std::array::from_fn::<f32, 9, _>(|i| if i < 6 { first[i] } else { last[i - 6] })
    };
    let mut sum = [Vec3::ZERO; 9];
    if let Some((n, data)) = sky.and_then(|s| Some((s.width() as usize, s.data.as_ref()?))) {
        for (i, p) in data.chunks_exact(8).enumerate() {
            let d = toward(i / (n * n), i % n, i / n % n, n);
            let c = Vec3::from_array(std::array::from_fn(|k| half::f16::from_le_bytes([p[k * 2], p[k * 2 + 1]]).to_f32()));
            // Texels in the corners cover less of the sky.
            let part = 4.0 / (n * n) as f32 / d.length().powi(3);
            sum.iter_mut().zip(waves(d.normalize())).for_each(|(s, w)| *s += c * w * part);
        }
    }
    let soft = |i: usize| [1.0, 2.0 / 3.0, 0.25][(i > 0) as usize + (i > 3) as usize];
    let mut out = Vec::with_capacity(N * N * 6 * 8);
    for i in 0..N * N * 6 {
        let w = waves(toward(i / (N * N), i % N, i / N % N, N).normalize());
        let c: Vec3 = (0..9).map(|i| sum[i] * w[i] * soft(i)).sum();
        for v in c.max(Vec3::ZERO).extend(1.0).to_array() {
            out.extend(half::f16::from_f32(v).to_le_bytes());
        }
    }
    cube(N as u32, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dull_light_is_the_mean_of_the_half_sky() {
        let sky = |f: &dyn Fn(Vec3) -> f32| {
            let n = 32;
            let v = |i: usize| f(toward(i / (n * n), i % n, i / n % n, n).normalize());
            let all = (0..n * n * 6).flat_map(|i| [v(i), v(i), v(i), 1.0]);
            cube(n as u32, all.flat_map(|v| half::f16::from_f32(v).to_le_bytes()).collect())
        };
        // Next to the middle of the faces to the right, up and down.
        let seen = |img: &Image| {
            let (n, data) = (img.width() as usize, img.data.as_ref().unwrap());
            [0, 2, 3].map(|face| {
                let at = ((face * n + n / 2) * n + n / 2) * 8;
                half::f16::from_le_bytes([data[at], data[at + 1]]).to_f32()
            })
        };
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.03);
        let even = seen(&dull_light(Some(&sky(&|_| 0.5))));
        assert!(near(even, [0.5; 3]), "{even:?}");
        let above = seen(&dull_light(Some(&sky(&|d| (d.y > 0.0) as u32 as f32))));
        // As much of the upper half as a surface that faces this way can see.
        let right = [0, 2, 3].map(|face| (1.0 + toward(face, 8, 8, 16).normalize().y) / 2.0);
        assert!(near(above, right), "{above:?} {right:?}");
        assert_eq!(seen(&dull_light(None)), [0.0; 3]);
    }
}
