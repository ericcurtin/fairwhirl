// SPDX-License-Identifier: Apache-2.0
//! Turns what `ink.rs` draws into pictures. The bundle for phones has most of them already.

pub use super::ink::*;
use crate::world::mips::{ready_made, smooth_sampler};
use bevy::{
    asset::RenderAssetUsages,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fairwhirl_content::course::Course;
use fairwhirl_texels::{Packed, chain, split};

pub fn image(c: &Canvas) -> Image {
    // Clear texels take a neighbour's colour through the weighted mips.
    let (all, n) = chain(c.bytes(), c.w, c.h, false);
    let size = Extent3d { width: c.w as u32, height: c.h as u32, depth_or_array_layers: 1 };
    let mut img =
        Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.data = Some(all);
    img.texture_descriptor.mip_level_count = n;
    img.sampler = smooth_sampler(true, 1);
    img
}

/// One that is shown dot for dot and needs no smaller levels.
pub fn exact(c: &Canvas) -> Image {
    let size = Extent3d { width: c.w as u32, height: c.h as u32, depth_or_array_layers: 1 };
    let mut img =
        Image::new(size, TextureDimension::D2, c.bytes(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.sampler = smooth_sampler(true, 1);
    img
}

/// Takes the pieces from a file of the bundle, the plans of a packed course from that, and draws those that
/// are not there. `blocks` tells whether the graphics card reads the pictures of phones.
pub fn pictures(file: &str, all: &[Piece], course: &Course, blocks: bool) -> Vec<Image> {
    let bundle = crate::bundle::phone().then(|| crate::bundle::read(file)).flatten();
    let mut made: HashMap<String, Packed> = bundle.and_then(|f| split(&f)).into_iter().flatten().collect();
    if let Some(p) = &course.pack {
        // The bundle has those of the course in the program.
        made.retain(|name, _| !name.starts_with("Plan"));
        made.extend(p.art(PLANS).and_then(|f| split(&f)).into_iter().flatten());
    }
    let ready: Vec<Option<Packed>> = all.iter().map(|p| made.remove(&format!("{p:?}"))).collect();
    let missing: Vec<usize> = (0..all.len()).filter(|i| ready[*i].is_none()).collect();
    let mut drawn = super::gallery::spread(missing.len(), |i| image(&all[missing[i]].draw(course))).into_iter();
    ready.into_iter().filter_map(|p| p.map(|p| ready_made(p, blocks, true)).or_else(|| drawn.next())).collect()
}

/// One colour that turns into another along the longer side, a stretched picture in place of a gradient
/// where that would cover the screen: the engine works those out anew for every dot.
pub fn fading(size: UVec2, from: Color, to: Color) -> Image {
    let n = size.max_element();
    let (from, to) = (Oklaba::from(from), Oklaba::from(to));
    let dot = |i: u32| Srgba::from(from.mix(&to, (i as f32 + 0.5) / n as f32)).to_u8_array();
    let size = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let data = (0..n).flat_map(dot).collect();
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_has_ink_and_every_mip() {
        let i = image(&Piece::Icon(Icon::Trophy).draw(&fairwhirl_content::courses()[0]));
        let d = i.data.unwrap_or_default();
        assert_eq!(d.len(), (0..7).map(|k| (96usize >> k).max(1).pow(2) * 4).sum::<usize>());
        assert!(d.chunks(4).any(|p| p[3] == 255));
    }
}
