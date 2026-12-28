// SPDX-License-Identifier: Apache-2.0
//! Mip levels for loaded pictures, so distant surfaces do not sparkle.

use crate::{handheld, studio::Args};
use bevy::{
    asset::{
        AssetLoader, LoadContext, RenderAssetUsages,
        io::{Reader, VecReader},
    },
    gltf::{
        GltfAssetLabel, GltfMaterial,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers},
        gltf,
    },
    image::{
        CompressedImageFormatSupport, CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageLoader, ImageLoaderError,
        ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
    },
    prelude::*,
    render::render_resource::{AstcBlock, AstcChannel, Extent3d, TextureDimension, TextureFormat},
};
use fairwhirl_texels::{Packed, chain, halve, most};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub fn smooth_sampler(clamp: bool, aniso: u16) -> ImageSampler {
    let mode = if clamp { ImageAddressMode::ClampToEdge } else { ImageAddressMode::Repeat };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: aniso,
        ..default()
    })
}

/// Set on small machines: people get by without their largest pictures.
pub static SMALL: AtomicBool = AtomicBool::new(false);

/// The longest side in handheld mode, when the pictures are not the small ones already.
fn limit(file: &Path, kind: &str) -> usize {
    let name = file.to_string_lossy();
    if name.starts_with("cover") || name.starts_with("ground") {
        return usize::MAX;
    }
    // Which picture of a model is skin is not known here.
    let use_ = if kind == "glb" && name.starts_with("people") {
        "skin"
    } else if kind == "glb" || name.contains("/tex/") {
        ""
    } else {
        "loose"
    };
    most(&name, use_) as usize
}

/// Adds the smaller levels to a picture from a file, on the thread that reads it.
fn complete(img: &mut Image, file: &Path) {
    let kind = file.extension().and_then(|e| e.to_str()).unwrap_or_default();
    // The light of each hole is worked out from the sky pictures, and the parts of the
    // ground are packed into one picture first, so those stay as they are.
    if (file.starts_with("sky") && kind == "png") || (file.starts_with("ground") && kind == "jpg") {
        img.asset_usage = RenderAssetUsages::MAIN_WORLD;
        return;
    }
    let d = &img.texture_descriptor;
    let ok = matches!(d.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
        && d.dimension == TextureDimension::D2
        && d.size.depth_or_array_layers == 1
        && d.mip_level_count == 1
        && d.size.width >= 32
        && d.size.height >= 32;
    let (w, h) = (d.size.width as usize, d.size.height as usize);
    let Some(data) = img.data.as_ref().filter(|v| ok && v.len() == w * h * 4) else { return };
    let times = if handheld::on() {
        let most = limit(file, kind);
        (0..5).find(|t| w.max(h) >> t <= most).unwrap_or(5)
    } else {
        (SMALL.load(Ordering::Relaxed) && w >= 1024 && h >= 1024 && file.starts_with("people")) as usize
    };
    let (mut small, holes) = (None, times > 0 && data.chunks_exact(4).any(|p| p[3] < 250));
    for t in 0..times {
        small = Some(halve(small.as_deref().unwrap_or(data), w >> t, h >> t, holes));
    }
    let first = small.or_else(|| img.data.take()).unwrap_or_default();
    let (all, n) = chain(first, w >> times, h >> times, true);
    let clamp = matches!(&img.sampler, ImageSampler::Descriptor(s) if s.address_mode_u == ImageAddressMode::ClampToEdge);
    img.data = Some(all);
    (img.texture_descriptor.size.width, img.texture_descriptor.size.height) = ((w >> times) as u32, (h >> times) as u32);
    img.texture_descriptor.mip_level_count = n;
    img.sampler = smooth_sampler(clamp, 4);
    // Only the graphics card needs it from here on.
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
}

const BLOCKS: TextureFormat = TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::UnormSrgb };
const BLOCKS_PLAIN: TextureFormat = TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::Unorm };

/// A picture of the bundle for phones. It has all its levels already.
pub fn ready_made(p: Packed, blocks: bool, clamp: bool) -> Image {
    let size = Extent3d { width: p.width, height: p.height, depth_or_array_layers: 1 };
    let (format, data) = if blocks { (BLOCKS, p.blocks) } else { (TextureFormat::Rgba8UnormSrgb, p.plain()) };
    let mut img = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = p.levels;
    img.sampler = smooth_sampler(clamp, 2);
    img
}

/// The same for a file and how it is asked for.
fn from_file(p: Packed, how: &ImageLoaderSettings, file: &Path, blocks: bool) -> Image {
    let clamp = matches!(&how.sampler, ImageSampler::Descriptor(s) if s.address_mode_u == ImageAddressMode::ClampToEdge);
    let mut img = ready_made(p, blocks, clamp);
    if !how.is_srgb {
        img.texture_descriptor.format = if blocks { BLOCKS_PLAIN } else { TextureFormat::Rgba8Unorm };
    }
    // The parts of the ground are put together first.
    if file.starts_with("ground") && file.extension().is_some_and(|e| e == "jpg") {
        img.asset_usage = RenderAssetUsages::MAIN_WORLD;
    }
    img
}

/// Reads pictures like the engine does, and adds their levels.
#[derive(TypePath)]
struct Pictures {
    plain: ImageLoader,
    /// Whether the graphics card reads the pictures of phones.
    blocks: bool,
}

impl AssetLoader for Pictures {
    type Asset = Image;
    type Settings = ImageLoaderSettings;
    type Error = ImageLoaderError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        how: &ImageLoaderSettings,
        at: &mut LoadContext<'_>,
    ) -> Result<Image, ImageLoaderError> {
        let mut file = vec![];
        reader.read_to_end(&mut file).await?;
        if let Some(p) = Packed::read(&file) {
            return Ok(from_file(p, how, at.path().path(), self.blocks));
        }
        let mut img = self.plain.load(&mut VecReader::new(file), how, at).await?;
        complete(&mut img, at.path().path());
        Ok(img)
    }

    fn extensions(&self) -> &[&str] {
        &["png", "jpg"]
    }
}

/// Adds the levels to the pictures inside a model.
#[derive(Clone, Default)]
struct Inside {
    done: bool,
}

impl GltfExtensionHandler for Inside {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_material(&mut self, at: &mut LoadContext<'_>, _: &gltf::Material, _: Handle<GltfMaterial>, _: &GltfMaterial, _: &str) {
        // Every picture is there before the first material.
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        let file = at.path().path().to_path_buf();
        // Each needs room for a copy of itself, so not all of a golfer's come at the same time.
        for first in (0..).step_by(4) {
            let found = (first..first + 4).map_while(|i| {
                let name = GltfAssetLabel::Texture(i).to_string();
                at.get_labeled(&name).and_then(|a| a.get::<Image>()).cloned().map(|img| (name, img))
            });
            let mut found: Vec<_> = found.collect();
            std::thread::scope(|s| {
                for (_, img) in &mut found {
                    let file = &file;
                    s.spawn(move || complete(img, file));
                }
            });
            let last = found.len() < 4;
            for (name, img) in found {
                at.add_labeled_asset(name, img);
            }
            if last {
                break;
            }
        }
    }
}

/// Whether the graphics card reads the pictures of phones.
pub fn blocks(can: Option<&CompressedImageFormatSupport>) -> bool {
    can.is_some_and(|c| c.0.contains(CompressedImageFormats::ASTC_LDR))
}

const NO_BLOCKS: &str = if cfg!(any(target_os = "android", target_os = "ios")) {
    "The graphics of this device cannot show the pictures of Fairwhirl, so the game does not run on it."
} else {
    "The graphics of this computer cannot show the small pictures for phones. Remove the folder assets-small, and Fairwhirl takes the usual ones."
};

pub struct MipsPlugin;

impl Plugin for MipsPlugin {
    fn build(&self, app: &mut App) {
        let hooks = app.world().resource::<GltfExtensionHandlers>().0.clone();
        let mut hooks = hooks.write_blocking();
        hooks.push(Box::new(Inside::default()));
        hooks.push(Box::new(super::few::Few::default()));
    }
    fn finish(&self, app: &mut App) {
        let blocks = blocks(app.world().get_resource());
        // Fewer than one phone in a thousand. What reads the blocks here knows only those of our own packer.
        if crate::bundle::phone() && !blocks {
            let why = "the graphics cannot read ASTC";
            if app.world().get_resource::<Args>().is_none_or(Args::alone) {
                warn!("{why}: many pictures are wrong");
            } else {
                crate::crash::unfit(why, NO_BLOCKS);
            }
        }
        app.register_asset_loader(Pictures { plain: ImageLoader::new(CompressedImageFormats::NONE), blocks });
    }
}
