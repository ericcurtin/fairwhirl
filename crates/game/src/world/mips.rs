// SPDX-License-Identifier: Apache-2.0
//! Mip levels for loaded pictures, so distant surfaces do not sparkle.

use crate::quality::{Quality, Tier};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat, TextureUsages},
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

pub fn add_mips(
    mut news: MessageReader<AssetEvent<Image>>,
    (server, q): (Res<AssetServer>, Res<Quality>),
    mut images: ResMut<Assets<Image>>,
) {
    for e in news.read() {
        let AssetEvent::Added { id } = e else { continue };
        // The light cube of each hole is worked out from the sky pictures, so those stay as they are.
        let file = server.get_path(*id);
        if file.as_ref().is_some_and(|p| p.path().starts_with("sky") && p.path().extension().is_some_and(|x| x == "png")) {
            continue;
        }
        // The parts of the ground are packed into one picture first.
        if file.as_ref().is_some_and(|p| p.path().starts_with("ground") && p.path().extension().is_some_and(|x| x == "jpg")) {
            continue;
        }
        let Some(img) = images.get(*id) else { continue };
        let d = &img.texture_descriptor;
        let ok = matches!(d.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
            && d.dimension == TextureDimension::D2
            && d.size.depth_or_array_layers == 1
            && d.mip_level_count == 1
            && !d.usage.contains(TextureUsages::RENDER_ATTACHMENT)
            && d.size.width >= 32
            && d.size.height >= 32;
        let (w, h) = (d.size.width as usize, d.size.height as usize);
        let Some(data) = img.data.as_ref().filter(|v| ok && v.len() == w * h * 4) else { continue };
        // Small screens get by without the largest level.
        let less = q.tier == Tier::Low && w >= 1024 && h >= 1024 && file.as_ref().is_some_and(|p| p.path().starts_with("people"));
        let (all, n) = if less {
            chain(&halve(data, w, h, data.chunks_exact(4).any(|p| p[3] < 250)), w / 2, h / 2)
        } else {
            chain(data, w, h)
        };
        let clamp = matches!(&img.sampler, ImageSampler::Descriptor(s) if s.address_mode_u == ImageAddressMode::ClampToEdge);
        let Some(mut img) = images.get_mut(*id) else { continue };
        img.data = Some(all);
        if less {
            (img.texture_descriptor.size.width, img.texture_descriptor.size.height) = (w as u32 / 2, h as u32 / 2);
        }
        img.texture_descriptor.mip_level_count = n;
        img.sampler = smooth_sampler(clamp, 4);
        // From a file: only the graphics card needs it from here on.
        if file.is_some() {
            img.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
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
