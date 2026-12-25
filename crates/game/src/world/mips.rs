// SPDX-License-Identifier: Apache-2.0
//! Mip levels for loaded pictures, so distant surfaces do not sparkle.

use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    gltf::{
        GltfAssetLabel, GltfMaterial,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers},
        gltf,
    },
    image::{
        CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageLoader, ImageLoaderError, ImageLoaderSettings,
        ImageSampler, ImageSamplerDescriptor,
    },
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
};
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

/// Halves an RGBA8 picture. Colour is weighted by alpha so cut-out edges stay clean.
pub fn halve(src: &[u8], w: usize, h: usize, cutout: bool) -> Vec<u8> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        let (y0, y1) = ((y * 2).min(h - 1), (y * 2 + 1).min(h - 1));
        for x in 0..nw {
            let (x0, x1) = ((x * 2).min(w - 1), (x * 2 + 1).min(w - 1));
            let px = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(a, b)| {
                let i = (b * w + a) * 4;
                [src[i] as u32, src[i + 1] as u32, src[i + 2] as u32, src[i + 3] as u32]
            });
            let o = &mut out[(y * nw + x) * 4..][..4];
            let sum_a: u32 = px.iter().map(|p| p[3]).sum();
            for c in 0..3 {
                o[c] = if cutout && sum_a > 0 {
                    (px.iter().map(|p| p[c] * p[3]).sum::<u32>() / sum_a) as u8
                } else {
                    ((px.iter().map(|p| p[c]).sum::<u32>() + 2) / 4) as u8
                };
            }
            o[3] = ((sum_a + 2) / 4) as u8;
        }
    }
    out
}

fn coverage(px: &[u8], scale: f32) -> f32 {
    let n = px.chunks_exact(4).filter(|p| p[3] as f32 * scale >= 127.5).count();
    n as f32 / (px.len() / 4) as f32
}

/// All levels one after another, and how many. Leaves keep their density as they shrink.
pub fn chain(base: &[u8], w: usize, h: usize) -> (Vec<u8>, u32) {
    let cutout = base.chunks_exact(4).any(|p| p[3] < 250);
    let want = if cutout { coverage(base, 1.0) } else { 1.0 };
    let (mut all, mut level, mut lw, mut lh, mut n) = (base.to_vec(), base.to_vec(), w, h, 1);
    while lw > 1 || lh > 1 {
        level = halve(&level, lw, lh, cutout);
        (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
        n += 1;
        if cutout && lw * lh > 16 {
            let (mut lo, mut hi) = (0.5f32, 4.0f32);
            for _ in 0..7 {
                let mid = (lo + hi) * 0.5;
                if coverage(&level, mid) < want { lo = mid } else { hi = mid }
            }
            let mut fixed = level.clone();
            fixed.chunks_exact_mut(4).for_each(|p| p[3] = (p[3] as f32 * hi).min(255.0) as u8);
            all.extend(fixed);
        } else {
            all.extend(&level);
        }
    }
    (all, n)
}

/// Set on small machines: people get by without their largest pictures.
pub static SMALL: AtomicBool = AtomicBool::new(false);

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
    let less = SMALL.load(Ordering::Relaxed) && w >= 1024 && h >= 1024 && file.starts_with("people");
    let (all, n) =
        if less { chain(&halve(data, w, h, data.chunks_exact(4).any(|p| p[3] < 250)), w / 2, h / 2) } else { chain(data, w, h) };
    let clamp = matches!(&img.sampler, ImageSampler::Descriptor(s) if s.address_mode_u == ImageAddressMode::ClampToEdge);
    img.data = Some(all);
    if less {
        (img.texture_descriptor.size.width, img.texture_descriptor.size.height) = (w as u32 / 2, h as u32 / 2);
    }
    img.texture_descriptor.mip_level_count = n;
    img.sampler = smooth_sampler(clamp, 4);
    // Only the graphics card needs it from here on.
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
}

/// Reads pictures like the engine does, and adds their levels.
#[derive(TypePath)]
struct Pictures(ImageLoader);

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
        let mut img = self.0.load(reader, how, at).await?;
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
        let found = (0..).map_while(|i| {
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
        for (name, img) in found {
            at.add_labeled_asset(name, img);
        }
    }
}

pub struct MipsPlugin;

impl Plugin for MipsPlugin {
    fn build(&self, app: &mut App) {
        let hooks = app.world().resource::<GltfExtensionHandlers>().0.clone();
        hooks.write_blocking().push(Box::new(Inside::default()));
    }
    fn finish(&self, app: &mut App) {
        app.register_asset_loader(Pictures(ImageLoader::new(CompressedImageFormats::NONE)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_has_every_level_and_keeps_leaves() {
        let mut px = vec![255u8; 64 * 32 * 4];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p[3] = if i % 4 == 0 { 255 } else { 0 };
        }
        let (all, n) = chain(&px, 64, 32);
        assert_eq!(n, 7);
        let texels: usize = [64 * 32, 32 * 16, 16 * 8, 8 * 4, 4 * 2, 2, 1].iter().sum();
        assert_eq!(all.len(), texels * 4);
        assert!(coverage(&all[64 * 32 * 4..][..32 * 16 * 4], 1.0) > 0.2);
    }
}
