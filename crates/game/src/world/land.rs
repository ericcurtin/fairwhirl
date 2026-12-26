// SPDX-License-Identifier: Apache-2.0
//! The course surface: meshes, field textures and the ground material.

use super::{look::Palette, mips::smooth_sampler};
use crate::order::Order;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{AttributeQuantization, Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::{HoleMap, terrain::Spot};
use fairwhirl_core::{Ground, flight::CUP};
use fairwhirl_texels::halve;
use glam::DVec2;

/// Layer order must match `ground.wesl`.
pub const LAYERS: [&str; 11] =
    ["fairway", "rough", "green", "sand", "sand_smooth", "beach", "rock", "scrub", "path", "seabed", "beach_wet"];

pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundExt>;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct GroundLook {
    pub origin: Vec2,
    pub size: Vec2,
    pub cup: Vec2,
    pub cup_radius: f32,
    pub has_sea: f32,
    /// 1 shows the slope grid.
    pub grid: f32,
    pub detail: f32,
    pub mowing: f32,
    pub bands: f32,
    pub fair: Vec4,
    pub rough: Vec4,
    pub sand: Vec4,
    pub rock: Vec4,
    pub cover: Vec4,
    pub reach: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct GroundExt {
    #[uniform(100)]
    pub look: GroundLook,
    #[texture(101, visibility(vertex, fragment))]
    #[sampler(103, visibility(vertex, fragment))]
    pub field_a: Handle<Image>,
    #[texture(102, visibility(vertex, fragment))]
    pub field_b: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(106, visibility(vertex, fragment))]
    pub colours: Handle<Image>,
    #[texture(105, dimension = "2d_array")]
    pub reliefs: Handle<Image>,
    #[texture(107, visibility(vertex, fragment))]
    pub noise: Handle<Image>,
}

impl MaterialExtension for GroundExt {
    fn vertex_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/ground_vertex.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/ground.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/ground.wesl".into()
    }
}

/// Source pictures of the ground, then the packed arrays made from them.
#[derive(Resource, Default)]
pub struct GroundArt {
    /// Files the layers are made of.
    names: Vec<String>,
    /// Colour, slope and roughness of each. In the bundle for phones the last two are one picture.
    parts: Vec<Vec<Handle<Image>>>,
    pub colours: Handle<Image>,
    pub reliefs: Handle<Image>,
    pub noise: Handle<Image>,
    pub ready: bool,
    work: Option<Task<[Image; 2]>>,
}

impl GroundArt {
    pub fn asked(&self) -> bool {
        !self.names.is_empty()
    }
    /// Asks for the pictures of a course, unless they are here already.
    pub fn want(&mut self, server: &AssetServer, names: &[String]) {
        if self.names == names {
            return;
        }
        let kinds: &[&str] = if crate::bundle::phone() { &["c", "n"] } else { &["c", "n", "r"] };
        let part = |n: &String| {
            let load = |k: &&str| {
                let plain = |s: &mut ImageLoaderSettings| s.is_srgb = false;
                let file = format!("ground/{n}_{k}.jpg");
                if *k == "c" { server.load(file) } else { server.load_builder().with_settings(plain).load(file) }
            };
            kinds.iter().map(load).collect()
        };
        (self.names, self.parts, self.ready) = (names.to_vec(), names.iter().map(part).collect(), false);
        self.work = None;
        self.noise = server.load("ground/noise.png");
    }
    /// Packs the layers once every picture has arrived, on other threads.
    pub fn pack(&mut self, images: &mut Assets<Image>, size: usize, aniso: u16) {
        if self.ready {
            return;
        }
        if let Some(work) = &mut self.work {
            let Some([colours, reliefs]) = block_on(poll_once(work)) else { return };
            (self.colours, self.reliefs) = (images.add(colours), images.add(reliefs));
            (self.work, self.ready) = (None, true);
            return;
        }
        if self.parts.is_empty() || !self.parts.iter().flatten().chain([&self.noise]).all(|h| images.contains(h)) {
            return;
        }
        // Two layers may share a picture.
        let ids: Vec<Vec<_>> = self.parts.iter().map(|p| p.iter().map(Handle::id).collect()).collect();
        let art: Art = ids.iter().flatten().filter_map(|id| Some((*id, images.remove(*id)?))).collect();
        self.parts.clear();
        if crate::bundle::phone() {
            [self.colours, self.reliefs] = [0, 1].map(|k| images.add(stack(ids.iter().map(|p| art.get(&p[k])), aniso)));
            self.ready = true;
            return;
        }
        self.work = Some(AsyncComputeTaskPool::get().spawn(async move { layers(&ids, &art, size, aniso) }));
    }
}

type Art = HashMap<AssetId<Image>, Image>;

/// The colours of all layers with their smaller levels, and the same for their relief.
fn layers(parts: &[Vec<AssetId<Image>>], art: &Art, size: usize, aniso: u16) -> [Image; 2] {
    let get = |id: &AssetId<Image>| {
        let img = art.get(id)?;
        Some(fit(img.data.as_deref()?, img.width() as usize, img.height() as usize, size))
    };
    let packed: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = parts
            .iter()
            .map(|p| {
                s.spawn(|| {
                    let (c, n, r) = (get(&p[0])?, get(&p[1])?, get(&p[2])?);
                    let relief: Vec<u8> =
                        n.chunks_exact(4).zip(r.chunks_exact(4)).flat_map(|(n, r)| [n[0], n[1], r[1], r[0]]).collect();
                    Some((levels(&c, size), levels(&relief, size)))
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
    });
    if packed.len() != LAYERS.len() {
        error!("some ground pictures could not be read");
        return [Image::default(), Image::default()];
    }
    let array = |pick: fn(&(Vec<u8>, Vec<u8>)) -> &Vec<u8>, format| {
        let mut data = Vec::with_capacity(packed.iter().map(|p| pick(p).len()).sum());
        packed.iter().for_each(|p| data.extend_from_slice(pick(p)));
        let mut img = Image::new_uninit(
            Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: LAYERS.len() as u32 },
            TextureDimension::D2,
            format,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.data = Some(data);
        img.texture_descriptor.mip_level_count = size.ilog2() + 1;
        img.sampler = smooth_sampler(false, aniso);
        img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
        img
    };
    [array(|p| &p.0, TextureFormat::Rgba8UnormSrgb), array(|p| &p.1, TextureFormat::Rgba8Unorm)]
}

/// Pictures of the bundle for phones as they are, one behind the other.
fn stack<'a>(layers: impl Iterator<Item = Option<&'a Image>>, aniso: u16) -> Image {
    let mut out: Option<Image> = None;
    for l in layers {
        let Some(data) = l.and_then(|l| l.data.as_ref()) else {
            error!("some ground pictures could not be read");
            return Image::default();
        };
        match (&mut out, l) {
            (None, Some(l)) => out = Some(l.clone()),
            (Some(Image { data: Some(all), .. }), _) if all.len().is_multiple_of(data.len()) => all.extend_from_slice(data),
            _ => return Image::default(),
        }
    }
    let mut img = out.unwrap_or_default();
    img.texture_descriptor.size.depth_or_array_layers = LAYERS.len() as u32;
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img.sampler = smooth_sampler(false, aniso);
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    img
}

/// The first level of a picture, halved until it is `size` wide. Small ones are repeated up.
fn fit(data: &[u8], mut w: usize, mut h: usize, size: usize) -> Vec<u8> {
    let mut px = data[..w * h * 4].to_vec();
    while w > size {
        px = halve(&px, w, h, false);
        (w, h) = (w / 2, h / 2);
    }
    if w == size && h == size {
        return px;
    }
    (0..size * size)
        .flat_map(|i| {
            let k = ((i / size) * h / size * w + (i % size) * w / size) * 4;
            [px[k], px[k + 1], px[k + 2], px[k + 3]]
        })
        .collect()
}

fn levels(base: &[u8], size: usize) -> Vec<u8> {
    let (mut all, mut level, mut s) = (base.to_vec(), base.to_vec(), size);
    while s > 1 {
        level = halve(&level, s, s, false);
        s /= 2;
        all.extend(&level);
    }
    all
}

fn field(map: &HoleMap, pick: impl Fn(&Spot) -> [f32; 4]) -> Image {
    let data = map.grid.iter().flat_map(|s| pick(s).map(|v| half::f16::from_f32(v.clamp(-200.0, 200.0)).to_le_bytes())).flatten();
    let mut img = Image::new(
        Extent3d { width: map.cols as u32, height: map.rows as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data.collect(),
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

/// Ground heights as a texture. Water and grass read it.
pub fn height_picture(map: &HoleMap) -> Image {
    Image::new(
        Extent3d { width: map.cols as u32, height: map.rows as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        map.grid.iter().flat_map(|s| s.height.to_le_bytes()).collect(),
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Textures and sizes that other materials share.
#[derive(Resource, Clone, Default)]
pub struct Fields {
    pub a: Handle<Image>,
    pub b: Handle<Image>,
    pub height: Handle<Image>,
    pub far: Handle<Image>,
    pub origin: Vec2,
    pub size: Vec2,
    pub far_origin: Vec2,
    pub far_size: Vec2,
    pub ground: Handle<GroundMaterial>,
}

struct Sheet {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    colour: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Sheet {
    fn new() -> Self {
        Self { pos: vec![], normal: vec![], colour: vec![], index: vec![] }
    }
    fn mesh(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal);
        if !self.colour.is_empty() {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colour);
        }
        m.with_inserted_indices(Indices::U32(self.index))
    }
    /// So many blocks each way, so that what is not in view can be left out.
    fn blocks(self, k: usize) -> Vec<Mesh> {
        if k < 2 {
            return vec![self.mesh()];
        }
        let x = |i: u32| Vec2::new(self.pos[i as usize][0], self.pos[i as usize][2]);
        let (low, high) = (x(0), x(self.pos.len() as u32 - 1));
        let mut all: Vec<_> = (0..k * k).map(|_| (Sheet::new(), HashMap::<u32, u32>::default())).collect();
        for t in self.index.chunks_exact(3) {
            let at = ((x(t[0]) + x(t[1]) + x(t[2])) / 3.0 - low) / (high - low) * k as f32;
            let (s, seen) = &mut all[(at.y as usize).min(k - 1) * k + (at.x as usize).min(k - 1)];
            for i in t {
                let n = *seen.entry(*i).or_insert_with(|| {
                    s.pos.push(self.pos[*i as usize]);
                    s.normal.push(self.normal[*i as usize]);
                    s.colour.extend(self.colour.get(*i as usize));
                    s.pos.len() as u32 - 1
                });
                s.index.push(n);
            }
        }
        all.into_iter().filter(|(s, _)| !s.index.is_empty()).map(|(s, _)| s.mesh()).collect()
    }
}

const CHUNK: usize = fairwhirl_content::terrain::TILE;

/// One square of land. `step` is the vertex spacing in metres.
fn chunk(map: &HoleMap, x0: f64, z0: f64, size: f64, step: f64) -> Mesh {
    let n = (size / step).round() as usize;
    let mut s = Sheet::new();
    // One extra ring hangs down to hide gaps between different steps.
    let e = step.min(0.5);
    for j in 0..n + 3 {
        for i in 0..n + 3 {
            let (ci, cj) = (i.clamp(1, n + 1) - 1, j.clamp(1, n + 1) - 1);
            let (x, z) = (x0 + ci as f64 * step, z0 + cj as f64 * step);
            let skirt = i == 0 || j == 0 || i == n + 2 || j == n + 2;
            let y = map.height(x, z) - if skirt { 0.6 + step } else { 0.0 };
            let dx = map.height(x + e, z) - map.height(x - e, z);
            let dz = map.height(x, z + e) - map.height(x, z - e);
            s.pos.push([(x - x0) as f32, y as f32, (z - z0) as f32]);
            s.normal.push(Vec3::new(-dx as f32, 2.0 * e as f32, -dz as f32).normalize().to_array());
        }
    }
    let w = (n + 3) as u32;
    for (i, j) in lanes(w - 1) {
        let a = j * w + i;
        if (i + j) % 2 == 0 {
            s.index.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        } else {
            s.index.extend([a, a + w, a + w + 1, a, a + w + 1, a + 1]);
        }
    }
    s.mesh()
}

/// The squares of a grid in narrow lanes. Graphics cards remember only the last few corners, and
/// would work out nearly all of them twice in long rows.
fn lanes(w: u32) -> impl Iterator<Item = (u32, u32)> {
    const WIDE: usize = 7;
    (0..w).step_by(WIDE).flat_map(move |a| (0..w).flat_map(move |j| (a..(a + WIDE as u32).min(w)).map(move |i| (i, j))))
}

/// The same in fewer bytes. Shore distances go below nought, so they need the wider kind.
fn small(mut m: Mesh) -> Mesh {
    let _ = m.compress_normals();
    let _ = m.quantize_colors(AttributeQuantization::Float16);
    m
}

/// Land around the hole on a coarse grid. Colour carries shore distance and beach.
fn distant(map: &HoleMap, mid: DVec2, reach: f64, step: f64, hole: Option<(DVec2, f64)>) -> (Sheet, Vec<f32>, usize) {
    let n = (reach * 2.0 / step) as usize + 1;
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    let mut spots = vec![Spot::default(); n * n];
    std::thread::scope(|s| {
        for (part, c) in spots.chunks_mut(n * n.div_ceil(jobs)).enumerate() {
            let first = part * n.div_ceil(jobs);
            s.spawn(move || {
                for (i, spot) in c.iter_mut().enumerate() {
                    let at = DVec2::new((i % n) as f64, (first + i / n) as f64) * step;
                    *spot = map.land.spot(mid - DVec2::splat(reach) + at);
                }
            });
        }
    });
    let far = DVec2::new((map.cols - 1) as f64, (map.rows - 1) as f64);
    let mut s = Sheet::new();
    let mut under = Vec::with_capacity(n * n);
    let h = |i: usize, j: usize| spots[j.min(n - 1) * n + i.min(n - 1)].height;
    for j in 0..n {
        for i in 0..n {
            let p = mid - DVec2::splat(reach) + DVec2::new(i as f64, j as f64) * step;
            let q = p - map.origin;
            let near = q.min(far - q).min_element() > step * 1.6;
            let inner = hole.is_some_and(|(c, r)| (p - c).abs().max_element() < r - step * 1.2);
            let spot = &spots[j * n + i];
            // Sink what finer land covers.
            let sink = if near || inner {
                30.0
            } else if q.min(far - q).min_element() > 0.0 {
                0.4
            } else {
                0.0
            };
            under.push(near || inner);
            s.pos.push([p.x as f32, spot.height - sink, p.y as f32]);
            let dx = h(i + 1, j) - h(i.saturating_sub(1), j);
            let dz = h(i, j + 1) - h(i, j.saturating_sub(1));
            s.normal.push(Vec3::new(-dx, 2.0 * step as f32, -dz).normalize().to_array());
            s.colour.push([(spot.shore / 100.0).clamp(-1.0, 1.0), spot.beach, 0.0, 1.0]);
        }
    }
    let w = n as u32;
    for (i, j) in lanes(w - 1) {
        let a = j * w + i;
        // Fully under finer land.
        if [a, a + 1, a + w, a + w + 1].iter().all(|v| under[*v as usize]) {
            continue;
        }
        s.index.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
    }
    let heights = spots.iter().map(|s| s.height).collect();
    (s, heights, n)
}

/// Land in kinds from fine to coarse, each shown from so many metres away up to the next.
#[derive(Component)]
pub struct Near(f32, f32);

/// Four squares belong together, and this is where they begin. Far away one coarse piece stands for them.
#[derive(Component)]
pub struct Four(Vec2);

/// Where coarser land begins, and where four squares become one.
const COARSER: [f32; 2] = [24.0, 72.0];
const FOUR: f32 = 150.0;

type Land<'a> = (Option<&'a Near>, Option<&'a Four>, &'a Transform, &'a mut Visibility);

pub fn refine(eye: Query<&GlobalTransform, With<crate::camera::Eye>>, mut all: Query<Land, Or<(With<Near>, With<Four>)>>) {
    let Ok(eye) = eye.single() else { return };
    let eye = eye.translation().xz();
    let away = |low: Vec2, size: usize| eye.distance(eye.clamp(low, low + size as f32));
    for (near, four, t, mut v) in &mut all {
        let joined = four.is_some_and(|f| away(f.0, CHUNK * 2) >= FOUR);
        let shown = match near {
            Some(n) => !joined && (n.0..n.1).contains(&away(t.translation.xz(), CHUNK)),
            None => joined,
        };
        v.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Everything made on a worker thread for one hole.
pub struct LandParts {
    /// Each with coarser ones for far away, on the lowest quality.
    chunks: Vec<(Vec3, Mesh, Vec<Mesh>)>,
    /// Coarse pieces for four squares.
    fours: Vec<(Vec3, Mesh)>,
    /// The nearer ring, then the one behind it.
    far: [Vec<Mesh>; 2],
    far_picture: Image,
    far_origin: Vec2,
    far_size: Vec2,
    field_a: Image,
    field_b: Image,
    height: Image,
}

pub fn build(map: &HoleMap, light: bool) -> LandParts {
    let (cw, ch) = ((map.cols - 1) / CHUNK, (map.rows - 1) / CHUNK);
    let mut spots = Vec::new();
    for j in 0..ch {
        for i in 0..cw {
            let mut step: f64 = 2.0;
            for b in (0..=CHUNK).step_by(2) {
                for a in (0..=CHUNK).step_by(2) {
                    let s = &map.grid[(j * CHUNK + b) * map.cols + i * CHUNK + a];
                    if s.green < 2.0 || s.bunker < 1.5 || s.tee < 1.0 {
                        step = step.min(0.5);
                    } else if s.fairway < 14.0 || (s.shore > -12.0 && s.shore < 26.0) {
                        step = step.min(1.0);
                    }
                }
            }
            spots.push((map.origin.x + (i * CHUNK) as f64, map.origin.y + (j * CHUNK) as f64, step));
        }
    }
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    let chunks = std::thread::scope(|s| {
        let parts: Vec<_> = spots
            .chunks(spots.len().div_ceil(jobs))
            .map(|c| {
                s.spawn(move || {
                    let make = |x: f64, z: f64, step: f64| {
                        let m = chunk(map, x, z, CHUNK as f64, step);
                        if light { small(m) } else { m }
                    };
                    c.iter()
                        .map(|(x, z, step)| {
                            let steps =
                                if light { [(step * 2.0).max(1.0), if *step < 2.0 { 2.0 } else { 4.0 }] } else { [0.0; 2] };
                            let coarse = steps.into_iter().filter(|s| *s > 0.0).map(|s| make(*x, *z, s)).collect();
                            (Vec3::new(*x as f32, 0.0, *z as f32), make(*x, *z, *step), coarse)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().filter_map(|p| p.join().ok()).flatten().collect()
    });
    let corners = (0..if light { ch / 2 } else { 0 }).flat_map(|j| (0..cw / 2).map(move |i| (i, j)));
    let fours = corners
        .map(|(i, j)| {
            let at = map.origin + DVec2::new(i as f64, j as f64) * 2.0 * CHUNK as f64;
            (Vec3::new(at.x as f32, 0.0, at.y as f32), small(chunk(map, at.x, at.y, 2.0 * CHUNK as f64, 4.0)))
        })
        .collect();
    let mid = (map.land.axis().at(map.length() * 0.5) / 16.0).round() * 16.0;
    let wide = if light { 2.0 } else { 1.0 };
    let (a, heights, n) = distant(map, mid, 1056.0, 8.0 * wide, None);
    let (b, _, _) = distant(map, mid, 7200.0, 48.0 * wide, Some((mid, 1056.0)));
    let far_picture = Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        heights.iter().flat_map(|h| h.to_le_bytes()).collect(),
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    LandParts {
        chunks,
        fours,
        far: if light {
            [a.blocks(6), b.blocks(5)].map(|all| all.into_iter().map(small).collect())
        } else {
            [a.blocks(1), b.blocks(1)]
        },
        far_picture,
        far_origin: (mid - DVec2::splat(1056.0)).as_vec2(),
        far_size: Vec2::splat((n - 1) as f32 * 8.0 * wide as f32),
        field_a: field(map, |s| [s.fairway, s.green, s.bunker, s.tee]),
        field_b: field(map, |s| [s.path, s.shore, s.side, s.beach]),
        height: height_picture(map),
    }
}

pub fn spawn(
    commands: &mut Commands,
    parent: Entity,
    map: &HoleMap,
    parts: LandParts,
    palette: &Palette,
    art: &GroundArt,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    grounds: &mut Assets<GroundMaterial>,
) -> Fields {
    // Field texel centres sit on the grid points.
    let origin = map.origin.as_vec2() - Vec2::splat(0.5);
    let size = Vec2::new(map.cols as f32, map.rows as f32);
    let (a, b) = (images.add(parts.field_a), images.add(parts.field_b));
    let look = GroundLook {
        origin,
        size,
        cup: map.pin.as_vec2(),
        cup_radius: CUP as f32,
        has_sea: map.land.has_sea() as u32 as f32,
        grid: 0.0,
        detail: 0.75,
        mowing: palette.stripes(),
        bands: palette.bands,
        fair: palette.fairway.extend(palette.snow),
        rough: palette.rough.extend(1.0),
        sand: palette.sand.extend(1.0),
        rock: palette.rock.extend(1.0),
        cover: palette.cover.extend(1.0),
        reach: palette.reach,
    };
    let ground = grounds.add(ExtendedMaterial {
        base: StandardMaterial::default(),
        extension: GroundExt {
            look,
            field_a: a.clone(),
            field_b: b.clone(),
            colours: art.colours.clone(),
            reliefs: art.reliefs.clone(),
            noise: art.noise.clone(),
        },
    });
    let mut put = |commands: &mut Commands, m: Mesh, at: Vec3, size: usize| {
        let mid = at + Vec3::new(0.5, 0.0, 0.5) * size as f32;
        let mid = Order::Middle(mid.with_y(map.height(mid.x as f64, mid.z as f64) as f32));
        let shape = (Mesh3d(meshes.add(m)), MeshMaterial3d(ground.clone()), super::water::mirrored());
        commands.spawn((shape, mid, Transform::from_translation(at), Visibility::default(), ChildOf(parent))).id()
    };
    let begin = map.origin.as_vec2();
    let four = |at: Vec3| begin + ((at.xz() - begin) / (2 * CHUNK) as f32 + 0.01).floor() * (2 * CHUNK) as f32;
    let mut joined = std::collections::HashSet::new();
    for (at, m) in parts.fours {
        joined.insert(four(at).as_ivec2());
        let id = put(commands, m, at, 2 * CHUNK);
        commands.entity(id).insert((NotShadowCaster, Four(four(at)), Visibility::Hidden));
    }
    for (at, m, coarse) in parts.chunks {
        let mut all = vec![put(commands, m, at, CHUNK)];
        all.extend(coarse.into_iter().map(|m| put(commands, m, at, CHUNK)));
        if all.len() < 2 {
            continue;
        }
        let from = [0.0].into_iter().chain(COARSER);
        for ((id, a), b) in all.into_iter().zip(from).zip(COARSER.into_iter().chain([f32::MAX])) {
            commands.entity(id).insert((NotShadowCaster, Near(a, b)));
            if joined.contains(&four(at).as_ivec2()) {
                commands.entity(id).insert(Four(four(at)));
            }
        }
    }
    for (i, m) in parts.far.into_iter().enumerate().flat_map(|(i, all)| all.into_iter().map(move |m| (i, m))) {
        commands.spawn((
            Order::Behind(i as u8),
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(ground.clone()),
            NotShadowCaster,
            super::water::mirrored(),
            ChildOf(parent),
        ));
    }
    Fields {
        a,
        b,
        height: images.add(parts.height),
        far: images.add(parts.far_picture),
        origin,
        size,
        far_origin: parts.far_origin,
        far_size: parts.far_size,
        ground,
    }
}
