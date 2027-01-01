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

/// The first layers are what one stands on. A phone may have a finer picture of each, one level that goes
/// in front of the others.
pub const NEAR: usize = 5;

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
    /// Corner of the picture of the wild land, then 1 / its size, then how much steep faces are walls of turf.
    pub wild: Vec4,
    pub path: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct GroundExt {
    #[uniform(100)]
    pub look: GroundLook,
    #[texture(101, dimension = "2d_array", visibility(vertex, fragment))]
    #[sampler(103, visibility(vertex, fragment))]
    pub field: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(106, visibility(vertex, fragment))]
    pub colours: Handle<Image>,
    #[texture(105, dimension = "2d_array")]
    pub reliefs: Handle<Image>,
    #[texture(107, visibility(vertex, fragment))]
    pub noise: Handle<Image>,
    #[texture(108, visibility(vertex, fragment))]
    pub wild: Handle<Image>,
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
    /// Whether the near layers have their finer level. All others then lie in theirs twice each way.
    pub fine: bool,
    pub colours: Handle<Image>,
    pub reliefs: Handle<Image>,
    pub noise: Handle<Image>,
    pub ready: bool,
    /// The course cannot do without any of them. Otherwise plain ground stands in for a lost one.
    strict: bool,
    /// The file of the first picture that could not be read.
    pub lost: Option<String>,
    /// Layers that are being made, by their place.
    work: Vec<(usize, Task<Option<[Vec<u8>; 2]>>)>,
    /// All layers one behind the other, as far as they are made.
    stacks: [Vec<u8>; 2],
    /// The same for a phone, where the pictures come ready.
    pile: Option<Task<[Image; 2]>>,
}

impl GroundArt {
    pub fn asked(&self) -> bool {
        !self.names.is_empty()
    }
    /// Plain ground is drawn where a picture is lost.
    pub fn stands_in(&self) -> bool {
        !self.strict
    }
    /// Asks for the pictures of a course, unless they are here already.
    pub fn want(&mut self, server: &AssetServer, names: &[String], strict: bool, fine: bool) {
        self.strict = strict;
        let fine = fine && names.iter().take(NEAR).all(|n| crate::bundle::list("ground/top", ".jpg").contains(&top(n, "c")));
        if self.names == names && self.fine == fine && self.lost.is_none() {
            return;
        }
        self.lost = None;
        self.fine = fine;
        (self.names, self.parts, self.ready) = (names.to_vec(), vec![], false);
        (self.work, self.stacks, self.pile) = (vec![], default(), None);
        (self.colours, self.reliefs) = default();
        self.noise = server.load("ground/noise.png");
        self.ask(server);
    }
    /// The pictures of a layer take 25 MB before they are packed, so only a few are on their way together.
    fn ask(&mut self, server: &AssetServer) {
        let phone = crate::bundle::phone();
        let kinds: &[&str] = if phone { &["c", "n"] } else { &["c", "n", "r"] };
        let busy = |a: &Self| a.parts.iter().filter(|p| !p.is_empty()).count() + a.work.len();
        while self.parts.len() < self.names.len() && (phone || busy(self) < 3) {
            let n = &self.names[self.parts.len()];
            let load = |k: &str, file: String| {
                let plain = |s: &mut ImageLoaderSettings| s.is_srgb = false;
                if k == "c" { server.load(file) } else { server.load_builder().with_settings(plain).load(file) }
            };
            let mut all: Vec<_> = kinds.iter().map(|k| load(k, format!("ground/{n}_{k}.jpg"))).collect();
            if self.fine && self.parts.len() < NEAR {
                all.extend(kinds.iter().map(|k| load(k, top(n, k))));
            }
            self.parts.push(all);
        }
    }
    /// Whether all of these are there or never will be. Notes the file of one that is lost.
    fn come<'a>(&mut self, server: &AssetServer, images: &Assets<Image>, all: impl Iterator<Item = &'a Handle<Image>>) -> bool {
        let mut all_here = true;
        for h in all.filter(|h| !images.contains(*h)) {
            if server.load_state(h).is_failed() {
                self.lost.get_or_insert_with(|| h.path().map_or_else(String::new, |p| p.to_string()));
            } else {
                all_here = false;
            }
        }
        all_here
    }
    /// Packs each layer as soon as its pictures have arrived, on other threads.
    pub fn pack(&mut self, server: &AssetServer, images: &mut Assets<Image>, size: usize, aniso: u16) {
        if self.ready || self.names.is_empty() {
            return;
        }
        let (parts, noise) = (self.parts.clone(), self.noise.clone());
        let even = self.come(server, images, [&noise].into_iter());
        if self.lost.is_some() && !images.contains(&noise) && even {
            _ = images.insert(&noise, plain(PLAIN[1]));
        }
        let here: Vec<bool> = parts.iter().map(|p| self.come(server, images, p.iter())).collect();
        if self.strict && self.lost.is_some() {
            return;
        }
        if crate::bundle::phone() {
            if let Some(pile) = &mut self.pile {
                if let Some(two) = block_on(poll_once(pile)) {
                    [self.colours, self.reliefs] = two.map(|i| images.add(i));
                    (self.pile, self.ready) = (None, true);
                }
                return;
            }
            if !even || here.contains(&false) {
                return;
            }
            // Two layers may share a picture.
            let ids: Vec<Vec<_>> = self.parts.iter().map(|p| p.iter().map(Handle::id).collect()).collect();
            let art: HashMap<_, _> = ids.iter().flatten().filter_map(|id| Some((*id, images.remove(*id)?))).collect();
            self.parts.clear();
            let fine = self.fine;
            let own = move |k: usize| {
                let layer = |p: &Vec<_>| {
                    let all = art.get(&p[k])?;
                    Some(if fine { larger(p.get(k + 2).and_then(|t| art.get(t)), all) } else { all.clone() })
                };
                let layers: Vec<Option<Image>> = ids.iter().map(layer).collect();
                stack(layers.iter().map(Option::as_ref), aniso)
            };
            self.pile = Some(AsyncComputeTaskPool::get().spawn(async move { [0, 1].map(own) }));
            return;
        }
        // Before any picture is taken out: until the frame ends the engine believes it is still here, and does not fetch it.
        self.ask(server);
        for k in 0..here.len() {
            if self.parts[k].is_empty() || !here[k] {
                continue;
            }
            let own = std::mem::take(&mut self.parts[k]);
            let mut get = |h: &Handle<Image>| {
                let shared = self.parts.iter().flatten().any(|o| o == h);
                if shared { images.get(h).cloned() } else { images.remove(h) }
            };
            let art: Vec<_> = own.iter().map(&mut get).collect();
            let make = move || layer(art, size).or_else(|| Some(PLAIN.map(|c| levels(c.repeat(size * size), size))));
            self.work.push((k, AsyncComputeTaskPool::get().spawn(async move { make() })));
        }
        let mut failed = false;
        let stacks = &mut self.stacks;
        self.work.retain_mut(|(k, task)| {
            let Some(made) = block_on(poll_once(task)) else { return true };
            for (all, one) in stacks.iter_mut().zip(made.iter().flatten()) {
                all.resize(one.len() * LAYERS.len(), 0);
                all[*k * one.len()..][..one.len()].copy_from_slice(one);
            }
            failed |= made.is_none();
            false
        });
        if failed {
            error!("some ground pictures could not be read");
            (self.work, self.stacks, self.ready) = (vec![], default(), true);
            return;
        }
        let all = self.parts.len() == self.names.len() && self.parts.iter().all(Vec::is_empty);
        if all && self.work.is_empty() && images.contains(&self.noise) {
            let [colours, reliefs] = std::mem::take(&mut self.stacks);
            self.colours = images.add(array(colours, size, TextureFormat::Rgba8UnormSrgb, aniso));
            self.reliefs = images.add(array(reliefs, size, TextureFormat::Rgba8Unorm, aniso));
            self.ready = true;
        }
    }
}

/// Colour and relief of the ground where its pictures are lost.
const PLAIN: [[u8; 4]; 2] = [[112, 124, 72, 255], [128, 128, 235, 235]];

fn plain(c: [u8; 4]) -> Image {
    let size = Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, c.to_vec(), TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// The colours of a layer with their smaller levels, and the same for its relief.
fn layer(art: Vec<Option<Image>>, size: usize) -> Option<[Vec<u8>; 2]> {
    let [c, n, r]: [Vec<u8>; 3] = (art.into_iter())
        .map(|img| {
            let img = img?;
            Some(fit(img.data.as_deref()?, img.width() as usize, img.height() as usize, size))
        })
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    let mut relief = Vec::with_capacity(n.len());
    n.chunks_exact(4).zip(r.chunks_exact(4)).for_each(|(n, r)| relief.extend([n[0], n[1], r[1], r[0]]));
    drop((n, r));
    Some([levels(c, size), levels(relief, size)])
}

/// Layers with all of their levels as one picture.
fn array(data: Vec<u8>, size: usize, format: TextureFormat, aniso: u16) -> Image {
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
}

/// The file with the finer level of a near layer.
fn top(name: &str, kind: &str) -> String {
    format!("ground/top/{name}_{kind}.jpg")
}

/// A layer of twice the size: with a finer level in front, or without one the same picture twice each way.
fn larger(top: Option<&Image>, all: &Image) -> Image {
    let mut out = all.clone();
    let d = &mut out.texture_descriptor;
    let (side, each) = (d.format.block_dimensions().0 as usize, d.format.block_copy_size(None).unwrap_or(4) as usize);
    let (width, levels) = (d.size.width as usize, d.mip_level_count);
    (d.size.width, d.size.height, d.mip_level_count) = (d.size.width * 2, d.size.height * 2, levels + 1);
    let Some(data) = &all.data else { return out };
    if let Some(top) = top.filter(|t| t.texture_descriptor.size == out.texture_descriptor.size)
        && let Some(first) = &top.data
    {
        out.data = Some([first.as_slice(), data].concat());
        return out;
    }
    let (mut px, mut from) = (Vec::with_capacity(data.len() * 4), 0);
    for l in 0..levels {
        let row = (width >> l).max(1).div_ceil(side);
        let twice = ((width * 2) >> l).div_ceil(side) / row;
        let level = &data[from..from + row * row * each];
        from += level.len();
        for _ in 0..twice {
            level.chunks_exact(row * each).for_each(|r| (0..twice).for_each(|_| px.extend_from_slice(r)));
        }
    }
    // The last level is one dot either way.
    px.extend_from_slice(&data[data.len() - each..]);
    out.data = Some(px);
    out
}

/// Pictures of the bundle for phones as they are, one behind the other.
fn stack<'a>(layers: impl Iterator<Item = Option<&'a Image>>, aniso: u16) -> Image {
    let layers: Vec<_> = layers.collect();
    let mut out: Option<Image> = None;
    // Any other layer stands in for a lost one.
    let bare = || array(PLAIN[0].repeat(LAYERS.len()), 1, TextureFormat::Rgba8Unorm, 1);
    let Some(spare) = layers.iter().flatten().find(|l| l.data.is_some()).copied() else { return bare() };
    for l in layers.into_iter().map(|l| l.filter(|l| l.data.is_some()).or(Some(spare))) {
        let Some(data) = l.and_then(|l| l.data.as_ref()) else { continue };
        match (&mut out, l) {
            (None, Some(l)) => out = Some(l.clone()),
            (Some(Image { data: Some(all), .. }), _) if all.len().is_multiple_of(data.len()) => all.extend_from_slice(data),
            _ => return bare(),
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

/// A picture and its smaller levels behind it.
fn levels(base: Vec<u8>, size: usize) -> Vec<u8> {
    let mut all = Vec::with_capacity(base.len() * 4 / 3 + 4);
    all.extend(&base);
    let (mut level, mut s) = (base, size);
    while s > 1 {
        level = halve(&level, s, s, false);
        s /= 2;
        all.extend(&level);
    }
    all
}

/// Two layers of one picture: small graphics cards allow 16 pictures for a pixel, and the ground needs them all.
fn field(map: &HoleMap) -> Image {
    let one = map.grid.iter().flat_map(|s| [s.fairway, s.green, s.bunker, s.tee]);
    let two = map.grid.iter().flat_map(|s| [s.path, s.shore, s.side, s.beach]);
    let data = one.chain(two).flat_map(|v| half::f16::from_f32(v.clamp(-200.0, 200.0)).to_le_bytes());
    let mut img = Image::new(
        Extent3d { width: map.cols as u32, height: map.rows as u32, depth_or_array_layers: 2 },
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

/// What covers the wild land: groves, stone, dry meadows, terraces. As wide as the nearer of the two far lands.
fn wild_picture(map: &HoleMap, mid: DVec2, heights: &[f32], n: usize, step: f64) -> Image {
    let wide = 2.0 * REACH;
    let (m, cell) = ((wide / step) as usize, wide / (n - 1) as f64);
    let corner = mid - DVec2::splat(REACH);
    let height = |i: usize, j: usize| heights[j.min(n - 1) * n + i.min(n - 1)];
    let mut px = vec![[0u8; 4]; m * m];
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    std::thread::scope(|s| {
        for (part, rows) in px.chunks_mut(m * m.div_ceil(jobs)).enumerate() {
            let first = part * m.div_ceil(jobs);
            s.spawn(move || {
                for (k, out) in rows.iter_mut().enumerate() {
                    let at = DVec2::new((k % m) as f64 + 0.5, (first + k / m) as f64 + 0.5) * step;
                    let p = corner + at;
                    let (from_mown, up) = if map.covers(p.x, p.y) {
                        (map.spot(p.x, p.y).from_mown(), map.normal(p.x, p.y).y)
                    } else {
                        let (i, j) = ((at.x / cell) as usize, (at.y / cell) as usize);
                        let fall = Vec2::new(height(i + 1, j) - height(i, j), height(i, j + 1) - height(i, j)) / cell as f32;
                        (99.0, 1.0 / (1.0 + fall.length_squared() as f64).sqrt())
                    };
                    let mut w = map.land.wild(p, from_mown, up);
                    // No groves stand in the playing grid, only the trees below.
                    let open = w.wood * (-map.land.outside(p) / 18.0).clamp(0.0, 1.0);
                    w.wood -= open;
                    w.dry += open * 0.6;
                    *out = [w.wood, w.stone, w.dry, w.terrace].map(|v| (v * 255.0) as u8);
                }
            });
        }
    });
    // Shade and fallen needles under the trees beside the hole too.
    for t in map.plants.iter().filter(|t| t.kind.is_tree()) {
        let at = DVec2::new(t.pos.x, t.pos.z);
        let (c, r) = ((at - corner) / step - 0.5, t.kind.build().crown * t.scale * 1.5 / step + 0.7);
        let much = 170.0 * ((map.spot(at.x, at.y).from_mown() - 6.0) / 12.0).clamp(0.0, 1.0);
        for y in (c.y - r).max(0.0) as usize..=((c.y + r) as usize).min(m - 1) {
            for x in (c.x - r).max(0.0) as usize..=((c.x + r) as usize).min(m - 1) {
                let near = 1.0 - (DVec2::new(x as f64, y as f64) - c).length() / r;
                let wood = &mut px[y * m + x][0];
                *wood = (*wood).max((much * (near * 1.6).clamp(0.0, 1.0)) as u8);
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: m as u32, height: m as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px.into_flattened(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = smooth_sampler(true, 1);
    img
}

/// White water round the hole, if the course has any.
fn surf_picture(map: &HoleMap, mid: DVec2, step: f64) -> Option<Image> {
    let land = map.land.baked().filter(|b| b.has_surf())?;
    let m = (2.0 * REACH / step) as usize;
    let mut px = vec![0u8; m * m];
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    std::thread::scope(|s| {
        for (part, rows) in px.chunks_mut(m * m.div_ceil(jobs)).enumerate() {
            let first = part * m.div_ceil(jobs);
            s.spawn(move || {
                for (k, out) in rows.iter_mut().enumerate() {
                    let at = DVec2::new((k % m) as f64 + 0.5, (first + k / m) as f64 + 0.5) * step;
                    *out = (land.surf(mid - DVec2::splat(REACH) + at) * 255.0) as u8;
                }
            });
        }
    });
    let mut img = Image::new(
        Extent3d { width: m as u32, height: m as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = smooth_sampler(true, 1);
    Some(img)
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
    pub field: Handle<Image>,
    pub height: Handle<Image>,
    pub far: Handle<Image>,
    /// White water, as wide as the far picture.
    pub surf: Option<Handle<Image>>,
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
        let high = (0..self.pos.len() as u32).map(x).fold(x(0), Vec2::max);
        let low = x(0);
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

/// Metres from the middle of the hole to the end of the nearer far land.
const REACH: f64 = 1056.0;
/// The same of the land behind that, for a property.
const MIDDLE: f64 = 2592.0;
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
        // Cut along the level, or the edge of a steep bank would have teeth.
        let drop = |b: u32, c: u32| (s.pos[b as usize][1] - s.pos[c as usize][1]).abs();
        let (over, down) = (drop(a + 1, a + w), drop(a, a + w + 1));
        let alike = (over - down).abs() < 0.05;
        if (alike && (i + j) % 2 == 0) || (!alike && over < down) {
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
        if hole.is_none() && hem(map, &mut s, [a, a + w, a + w + 1, a + 1]) {
            continue;
        }
        s.index.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
    }
    let heights = spots.iter().map(|s| s.height).collect();
    (s, heights, n)
}

/// A square at the edge of the finer land. Where that edge is far from straight, on cliffs, the
/// square follows it with more corners, or a wall would stand there. The corners go round to the left.
fn hem(map: &HoleMap, s: &mut Sheet, round: [u32; 4]) -> bool {
    let place = |s: &Sheet, i: u32| DVec2::new(s.pos[i as usize][0] as f64, s.pos[i as usize][2] as f64);
    let on_edge = |p: DVec2| map.land.outside(p).abs() < 0.01;
    for k in 0..4 {
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| round[(k + i) % 4]);
        let (p, q) = (place(s, a), place(s, b));
        if !on_edge(p) || !on_edge(q) {
            continue;
        }
        let (from, to) = (s.pos[a as usize][1] as f64, s.pos[b as usize][1] as f64);
        let parts = p.distance(q).round() as usize;
        let at = |i: usize| p.lerp(q, i as f64 / parts as f64);
        let heights: Vec<f64> = (1..parts).map(|i| map.height(at(i).x, at(i).y)).collect();
        let off = |(i, h): (usize, &f64)| (h - (from + (to - from) * (i + 1) as f64 / parts as f64)).abs();
        if heights.iter().enumerate().map(off).fold(0.0, f64::max) < 0.4 {
            continue;
        }
        // What lies below the finer land would stick out here.
        if map.land.outside((place(s, c) + place(s, d)) * 0.5) <= 0.0 {
            return true;
        }
        let (ca, cb) = (s.colour[a as usize], s.colour[b as usize]);
        let mut last = a;
        for (i, h) in heights.iter().enumerate() {
            let (x, n) = (at(i + 1), map.normal(at(i + 1).x, at(i + 1).y));
            let share = (i + 1) as f32 / parts as f32;
            s.pos.push([x.x as f32, *h as f32, x.y as f32]);
            s.normal.push(n.as_vec3().to_array());
            s.colour.push(std::array::from_fn(|j| ca[j] + (cb[j] - ca[j]) * share));
            let new = s.pos.len() as u32 - 1;
            s.index.extend([d, last, new]);
            last = new;
        }
        s.index.extend([d, last, b, d, b, c]);
        return true;
    }
    false
}

/// Land in kinds from fine to coarse, each shown from so many metres away up to the next. The last is
/// how wide it is.
#[derive(Component)]
pub struct Near(f32, f32, f32);

/// The larger piece that stands for this one: where it begins, how wide it is, and from how far away.
#[derive(Component)]
pub struct Under(Vec2, f32, f32);

/// Where coarser land begins. Behind the last of them four squares are one piece, and further away
/// sixteen: as coarse as they were by themselves, but a phone has fewer pieces to hand over.
const COARSER: [f32; 2] = [24.0, 72.0];
const SIXTEEN: f32 = 150.0;

type Land<'a> = (&'a Near, Option<&'a Under>, &'a Transform, &'a mut Visibility);

pub fn refine(eye: Query<&GlobalTransform, With<crate::camera::Eye>>, mut all: Query<Land>) {
    let Ok(eye) = eye.single() else { return };
    let eye = eye.translation().xz();
    let away = |low: Vec2, size: f32| eye.distance(eye.clamp(low, low + size));
    for (near, under, t, mut v) in &mut all {
        let joined = under.is_some_and(|u| away(u.0, u.1) >= u.2);
        let shown = !joined && (near.0..near.1).contains(&away(t.translation.xz(), near.2));
        v.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Everything made on a worker thread for one hole.
pub struct LandParts {
    /// Each with coarser ones for far away, on the lowest quality.
    chunks: Vec<(Vec3, Mesh, Vec<Mesh>)>,
    /// Coarse pieces for four and for sixteen squares, with how many are in a row and where they are shown.
    joined: Vec<(Vec3, usize, [f32; 2], Mesh)>,
    /// Which larger pieces there are, by squares in a row and corner.
    there: std::collections::HashSet<(usize, IVec2)>,
    /// The nearer ring, then those behind it.
    far: Vec<Vec<Mesh>>,
    far_picture: Image,
    wild: Image,
    far_origin: Vec2,
    far_size: Vec2,
    surf: Option<Image>,
    field: Image,
    height: Image,
}

/// The middle of the far land, set so that its corners lie on the edge of the grid.
fn middle(map: &HoleMap) -> DVec2 {
    ((map.land.axis().at(map.length() * 0.5) - map.origin) / 16.0).round() * 16.0 + map.origin
}

pub fn build(map: &HoleMap, light: bool) -> LandParts {
    let (cw, ch) = ((map.cols - 1) / CHUNK, (map.rows - 1) / CHUNK);
    let mut spots = Vec::new();
    for j in 0..ch {
        for i in 0..cw {
            let (mut step, mut path): (f64, bool) = (2.0, false);
            for b in (0..=CHUNK).step_by(2) {
                for a in (0..=CHUNK).step_by(2) {
                    let s = &map.grid[(j * CHUNK + b) * map.cols + i * CHUNK + a];
                    path |= s.path < 1.0;
                    if s.green < 2.0 || s.bunker < 1.5 || s.tee < 1.0 {
                        step = step.min(0.5);
                    } else if s.fairway < 14.0 || (s.shore > -12.0 && s.shore < 26.0) {
                        step = step.min(1.0);
                    }
                }
            }
            spots.push((map.origin.x + (i * CHUNK) as f64, map.origin.y + (j * CHUNK) as f64, step, path));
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
                        .map(|(x, z, step, path)| {
                            // A path would have gaps between corners 4 m apart.
                            let near = if *path { (step * 2.0).min(2.0) } else { step * 2.0 };
                            let steps = if light { [near.max(1.0), if *step < 2.0 { 2.0 } else { 4.0 }] } else { [0.0; 2] };
                            let coarse = steps.into_iter().filter(|s| *s > 0.0).map(|s| make(*x, *z, s)).collect();
                            (Vec3::new(*x as f32, 0.0, *z as f32), make(*x, *z, *step), coarse)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().filter_map(|p| p.join().ok()).flatten().collect()
    });
    let joined = |k: usize| {
        let all = (0..if light { ch / k } else { 0 }).flat_map(move |j| (0..cw / k).map(move |i| (i, j)));
        all.flat_map(|(i, j)| {
            let at = map.origin + DVec2::new(i as f64, j as f64) * (k * CHUNK) as f64;
            let fine = |b: usize| spots[b * cw + i * k..][..k].iter().any(|s| s.2 < 2.0);
            // Four squares are nearer, where the finer kinds of land keep a corner every 2 m.
            let steps = match k {
                2 if (j * k..j * k + k).any(fine) => vec![(2.0, [COARSER[1], SIXTEEN]), (4.0, [SIXTEEN, f32::MAX])],
                2 => vec![(4.0, [COARSER[1], f32::MAX])],
                _ => vec![(4.0, [SIXTEEN, f32::MAX])],
            };
            let make = move |step| small(chunk(map, at.x, at.y, (k * CHUNK) as f64, step));
            steps.into_iter().map(move |(step, seen)| (Vec3::new(at.x as f32, 0.0, at.y as f32), k, seen, make(step)))
        })
        .collect::<Vec<_>>()
    };
    let joined = [joined(2), joined(4)].concat();
    let mid = middle(map);
    let wide = if light { 2.0 } else { 1.0 };
    let (a, heights, n) = distant(map, mid, REACH, 8.0 * wide, None);
    // Islands and mountains of a property are drawn finer than the plain sea and land behind them, with
    // fewer corners in all.
    let behind = match map.land.baked() {
        Some(_) => vec![
            distant(map, mid, MIDDLE, 24.0 * wide, Some((mid, REACH))).0,
            distant(map, mid, 7200.0, 96.0 * wide, Some((mid, MIDDLE))).0,
        ],
        None => vec![distant(map, mid, 7200.0, 48.0 * wide, Some((mid, REACH))).0],
    };
    let wild = wild_picture(map, mid, &heights, n, if light { 8.0 } else { 4.0 });
    let far_picture = Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        heights.iter().flat_map(|h| h.to_le_bytes()).collect(),
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    LandParts {
        surf: surf_picture(map, mid, if light { 4.0 } else { 2.0 }),
        wild,
        chunks,
        there: joined.iter().map(|(at, k, ..)| (*k, at.xz().as_ivec2())).collect(),
        joined,
        far: [(a, 4)]
            .into_iter()
            .chain(behind.into_iter().map(|b| (b, 3)))
            .map(|(s, k)| if light { s.blocks(k).into_iter().map(small).collect() } else { s.blocks(1) })
            .collect(),
        far_picture,
        far_origin: (mid - DVec2::splat(REACH)).as_vec2(),
        far_size: Vec2::splat((n - 1) as f32 * 8.0 * wide as f32),
        field: field(map),
        height: height_picture(map),
    }
}

/// The pictures and the material of the land. Its pieces come after them.
pub fn fields(
    map: &HoleMap,
    parts: &mut LandParts,
    palette: &Palette,
    art: &GroundArt,
    images: &mut Assets<Image>,
    grounds: &mut Assets<GroundMaterial>,
) -> Fields {
    // Field texel centres sit on the grid points.
    let origin = map.origin.as_vec2() - Vec2::splat(0.5);
    let size = Vec2::new(map.cols as f32, map.rows as f32);
    let mut add = |i: &mut Image| images.add(std::mem::take(i));
    let field = add(&mut parts.field);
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
        wild: parts.far_origin.extend(1.0 / parts.far_size.x).extend(palette.turf),
        path: palette.path.extend(if art.fine { 2.0 } else { 1.0 }),
    };
    let ground = grounds.add(ExtendedMaterial {
        base: StandardMaterial::default(),
        extension: GroundExt {
            look,
            field: field.clone(),
            colours: art.colours.clone(),
            reliefs: art.reliefs.clone(),
            noise: art.noise.clone(),
            wild: add(&mut parts.wild),
        },
    });
    Fields {
        field,
        height: add(&mut parts.height),
        far: add(&mut parts.far_picture),
        surf: parts.surf.as_mut().map(&mut add),
        origin,
        size,
        far_origin: parts.far_origin,
        far_size: parts.far_size,
        ground,
    }
}

impl LandParts {
    /// Puts up to `most` pieces in their places. False when there are no more.
    pub fn lay(
        &mut self,
        commands: &mut Commands,
        parent: Entity,
        map: &HoleMap,
        ground: &Handle<GroundMaterial>,
        meshes: &Assets<Mesh>,
        later: &mut super::Later,
        most: usize,
    ) -> bool {
        let mut put = |commands: &mut Commands, m: Mesh, at: Vec3, size: usize| {
            let mid = at + Vec3::new(0.5, 0.0, 0.5) * size as f32;
            let mid = Order::Middle(mid.with_y(map.height(mid.x as f64, mid.z as f64) as f32));
            let shape = (Mesh3d(later.add(meshes, m)), MeshMaterial3d(ground.clone()), super::water::mirrored());
            commands.spawn((shape, mid, Transform::from_translation(at), Visibility::default(), ChildOf(parent))).id()
        };
        let begin = map.origin.as_vec2();
        let low = |at: Vec3, wide: f32| begin + ((at.xz() - begin) / wide + 0.01).floor() * wide;
        let wide = |k: usize| (k * CHUNK) as f32;
        let there = &self.there;
        // What belongs to a larger piece gives way to it.
        let under = |at: Vec3, k: usize, from: f32| {
            let l = low(at, wide(k));
            there.contains(&(k, l.as_ivec2())).then_some(Under(l, wide(k), from))
        };
        let joined = self.joined.drain(..self.joined.len().min(most));
        let mut left = most - joined.len();
        for (at, k, [from, to], m) in joined {
            let id = put(commands, m, at, k * CHUNK);
            commands.entity(id).insert((NotShadowCaster, Near(from, to, wide(k)), Visibility::Hidden));
            if let Some(u) = under(at, 4, SIXTEEN).filter(|_| k == 2) {
                commands.entity(id).insert(u);
            }
        }
        while left > 0
            && let Some((at, m, coarse)) = self.chunks.pop()
        {
            let mut all = vec![put(commands, m, at, CHUNK)];
            all.extend(coarse.into_iter().map(|m| put(commands, m, at, CHUNK)));
            left = left.saturating_sub(all.len());
            if all.len() < 2 {
                continue;
            }
            let from = [0.0].into_iter().chain(COARSER);
            for ((id, a), b) in all.into_iter().zip(from).zip(COARSER.into_iter().chain([f32::MAX])) {
                commands.entity(id).insert((NotShadowCaster, Near(a, b, wide(1))));
                if let Some(u) = under(at, 2, COARSER[1]) {
                    commands.entity(id).insert(u);
                }
            }
        }
        for (i, far) in self.far.iter_mut().enumerate() {
            for m in far.drain(..far.len().min(left)) {
                left -= 1;
                commands.spawn((
                    Order::Behind(i as u8),
                    Mesh3d(later.add(meshes, m)),
                    MeshMaterial3d(ground.clone()),
                    NotShadowCaster,
                    super::water::mirrored(),
                    ChildOf(parent),
                ));
            }
        }
        !self.joined.is_empty() || !self.chunks.is_empty() || self.far.iter().any(|f| !f.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fetches the ground of a course from an empty bundle until something is known.
    fn from_nothing(strict: bool) -> (bool, Option<String>) {
        let empty = std::env::temp_dir().join(format!("fairwhirl-empty-{strict}-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let mut app = App::new();
        let files = AssetPlugin { file_path: empty.to_string_lossy().into_owned(), ..default() };
        app.add_plugins((MinimalPlugins, files, bevy::image::ImagePlugin::default())).init_resource::<GroundArt>();
        let loader = bevy::image::ImageLoader::new(bevy::image::CompressedImageFormats::NONE);
        app.register_asset_loader(loader);
        let names: Vec<String> = LAYERS.iter().map(|l| l.to_string()).collect();
        app.add_systems(Update, move |mut a: ResMut<GroundArt>, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>| {
            if !a.asked() {
                a.want(&server, &names, strict, false);
            }
            a.pack(&server, &mut images, 8, 1);
        });
        let begin = std::time::Instant::now();
        let known = |a: &GroundArt| a.ready || strict && a.lost.is_some();
        while !known(app.world().resource::<GroundArt>()) && begin.elapsed().as_secs() < 30 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        std::fs::remove_dir_all(&empty).ok();
        let a = app.world().resource::<GroundArt>();
        (a.ready, a.lost.clone())
    }

    /// A picture of one dot, whatever the file holds.
    #[derive(bevy::reflect::TypePath)]
    struct Dot;

    impl bevy::asset::AssetLoader for Dot {
        type Asset = Image;
        type Settings = ImageLoaderSettings;
        type Error = std::io::Error;
        async fn load(
            &self,
            _: &mut dyn bevy::asset::io::Reader,
            _: &ImageLoaderSettings,
            _: &mut bevy::asset::LoadContext<'_>,
        ) -> std::io::Result<Image> {
            Ok(plain(PLAIN[0]))
        }
        fn extensions(&self) -> &[&str] {
            &["jpg", "png"]
        }
    }

    /// Two layers of one picture: the second is not asked for in the frame in which the first lets go of it.
    #[test]
    fn layers_that_share_a_picture_all_come() {
        let here = std::env::temp_dir().join(format!("fairwhirl-shared-{}", std::process::id()));
        std::fs::create_dir_all(here.join("ground")).unwrap();
        for f in ["noise.png", "sand_c.jpg", "sand_n.jpg", "sand_r.jpg"] {
            std::fs::write(here.join("ground").join(f), "-").unwrap();
        }
        let mut app = App::new();
        let files = AssetPlugin { file_path: here.to_string_lossy().into_owned(), ..default() };
        app.add_plugins((MinimalPlugins, files)).init_asset::<Image>().register_asset_loader(Dot);
        app.init_resource::<GroundArt>();
        app.add_systems(Update, |mut a: ResMut<GroundArt>, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>| {
            if !a.asked() {
                a.want(&server, &LAYERS.map(|_| "sand".to_string()), true, false);
            }
            a.pack(&server, &mut images, 1, 1);
        });
        for round in 0..20 {
            app.insert_resource(GroundArt::default());
            let begin = std::time::Instant::now();
            while !app.world().resource::<GroundArt>().ready {
                assert!(begin.elapsed().as_secs() < 20, "round {round}: the ground never comes");
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let a = app.world().resource::<GroundArt>();
            let colours = app.world().resource::<Assets<Image>>().get(&a.colours).unwrap();
            assert_eq!(colours.data.as_ref().unwrap(), &PLAIN[0].repeat(LAYERS.len()));
        }
        std::fs::remove_dir_all(&here).ok();
    }

    /// Every level of a layer of twice the size has its place, and the picture lies in it twice each way.
    #[test]
    fn layers_of_two_sizes_fit_together() {
        let px: Vec<u8> = (0..32 * 32).flat_map(|i| [(i % 32 * 8) as u8, (i / 32 * 8) as u8, 90, 255]).collect();
        let packed = |s: usize| fairwhirl_texels::Packed::new(&fit(&px, 32, 32, s), s as u32, s as u32, false).unwrap();
        for blocks in [false, true] {
            let own = super::super::mips::ready_made(packed(32), blocks, false);
            let whole = super::super::mips::ready_made(packed(64), blocks, false);
            let twice = larger(None, &own);
            assert_eq!(twice.texture_descriptor.size, whole.texture_descriptor.size);
            assert_eq!(twice.texture_descriptor.mip_level_count, whole.texture_descriptor.mip_level_count);
            let (a, b) = (twice.data.unwrap(), own.data.clone().unwrap());
            assert_eq!(a.len(), whole.data.as_ref().unwrap().len());
            // 8 blocks of 16 bytes or 32 dots of 4.
            let row = 128;
            assert!(a[..row] == b[..row] && a[row..row * 2] == b[..row] && a[row * 2..row * 3] == b[row..row * 2]);
            // With the finer level it is the same as if it had been packed in one.
            let mut first = whole.clone();
            first.texture_descriptor.mip_level_count = 1;
            first.data.as_mut().unwrap().truncate(row * row / if blocks { 4 } else { 1 });
            let joined = larger(Some(&first), &own);
            assert_eq!(joined.data.unwrap().len(), whole.data.as_ref().unwrap().len());
            // Where they do not fit it is plain ground, still with all its layers.
            let odd = stack([Some(&own), Some(&whole)].into_iter(), 1);
            assert_eq!(odd.texture_descriptor.size.depth_or_array_layers, LAYERS.len() as u32);
        }
    }

    /// A picture that is missing is told, and nobody waits for it for ever.
    #[test]
    fn a_lost_picture_is_told() {
        let (ready, lost) = from_nothing(true);
        assert!(!ready && lost.is_some_and(|f| f.starts_with("ground/")));
        let (ready, lost) = from_nothing(false);
        assert!(ready && lost.is_some(), "plain ground stands in");
    }

    /// Where the fine land ends, the far land begins at the same height, on cliffs too.
    #[test]
    fn no_wall_at_the_edge_of_the_fine_land() {
        let course = &fairwhirl_content::courses()[0];
        for hole in [0, 3, 6, 9, 15] {
            let map = HoleMap::new(&course.holes[hole], fairwhirl_content::hole_seed(course, hole), 0);
            for step in [8.0, 16.0] {
                let (sheet, ..) = distant(&map, middle(&map), REACH, step, None);
                let at = |i: u32| Vec3::from(sheet.pos[i as usize]).as_dvec3();
                let mut seen = 0;
                for t in sheet.index.chunks_exact(3) {
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| (at(a), at(b))) {
                        let m = (a + b) * 0.5;
                        if [a, b, m].iter().all(|p| map.land.outside(p.xz()).abs() < 0.01) {
                            seen += 1;
                            let gap = (map.height(m.x, m.z) - m.y).abs();
                            assert!(gap < 0.9, "hole {}, step {step}: {gap:.1} m at {m:.0}", hole + 1);
                        }
                    }
                }
                assert!(seen > 60, "hole {}: {seen}", hole + 1);
            }
        }
    }

    /// Wherever the camera is, one piece and no more stands for every square.
    #[test]
    fn every_square_of_land_is_there_once() {
        use bevy::ecs::system::RunSystemOnce;
        let courses = fairwhirl_content::courses();
        for hole in [0, 6] {
            let course = courses[0].clone();
            let map = HoleMap::new(&course.holes[hole], fairwhirl_content::hole_seed(&course, hole), 0);
            let (mut w, parts) = (World::new(), build(&map, true));
            let pieces: Vec<_> =
                (parts.chunks.iter().map(|c| (c.0, CHUNK))).chain(parts.joined.iter().map(|j| (j.0, j.1 * CHUNK))).collect();
            let root = w.spawn_empty().id();
            let (seen, mut parts) = (map.clone(), Some(parts));
            let make =
                move |mut commands: Commands, mut images: ResMut<Assets<Image>>, mut grounds: ResMut<Assets<GroundMaterial>>| {
                    let (meshes, mut later, palette) = (Assets::default(), super::super::Later::default(), Palette::new(&course));
                    let mut parts = parts.take().unwrap();
                    let art = GroundArt::default();
                    let f = fields(&seen, &mut parts, &palette, &art, &mut images, &mut grounds);
                    while parts.lay(&mut commands, root, &seen, &f.ground, &meshes, &mut later, 7) {}
                };
            w.init_resource::<Assets<Image>>();
            w.init_resource::<Assets<GroundMaterial>>();
            w.run_system_once(make).unwrap();
            let begin = map.origin.as_vec2();
            let (across, deep) = ((map.cols - 1) / CHUNK, (map.rows - 1) / CHUNK);
            let eye = w.spawn((crate::camera::Eye, GlobalTransform::default())).id();
            let mut most = 0;
            for at in pieces.iter().step_by(7).map(|p| p.0 + Vec3::new(9.0, 3.0, 21.0)) {
                *w.get_mut::<GlobalTransform>(eye).unwrap() = Transform::from_translation(at).into();
                w.run_system_once(refine).unwrap();
                let mut there = vec![0; across * deep];
                let mut all = w.query::<(&Near, &Transform, &Visibility)>();
                for (n, t, _) in all.iter(&w).filter(|a| *a.2 != Visibility::Hidden) {
                    let (low, k) = (((t.translation.xz() - begin) / CHUNK as f32).round().as_uvec2(), n.2 as usize / CHUNK);
                    for j in 0..k {
                        (0..k).for_each(|i| there[(low.y as usize + j) * across + low.x as usize + i] += 1);
                    }
                }
                assert!(there.iter().all(|n| *n == 1), "hole {hole}, seen from {at}: {there:?}");
                most = most.max(all.iter(&w).filter(|a| *a.2 != Visibility::Hidden).count());
            }
            assert!(most < across * deep, "nothing is joined");
        }
    }
}
