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
    let (all, n) = chain(&c.bytes(), c.w, c.h, false);
    let size = Extent3d { width: c.w as u32, height: c.h as u32, depth_or_array_layers: 1 };
    let mut img =
        Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.data = Some(all);
    img.texture_descriptor.mip_level_count = n;
    img.sampler = smooth_sampler(true, 1);
    img
}

/// Takes the pieces from a file of the bundle and draws those that are not there. `blocks` tells
/// whether the graphics card reads the pictures of phones.
pub fn pictures(file: &str, all: &[Piece], course: &Course, blocks: bool) -> Vec<Image> {
    let made = crate::bundle::phone().then(|| crate::bundle::read(file)).flatten().and_then(|f| split(&f));
    let mut made: HashMap<String, Packed> = made.into_iter().flatten().collect();
    if all.iter().all(|p| made.contains_key(&format!("{p:?}"))) {
        let own = |p: &Piece| made.remove(&format!("{p:?}")).map(|p| ready_made(p, blocks, true));
        return all.iter().filter_map(own).collect();
    }
    super::gallery::spread(all.len(), |i| image(&all[i].draw(course)))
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
