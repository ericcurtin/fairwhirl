// SPDX-License-Identifier: MIT OR Apache-2.0
//! Fairwhirl: a large picture goes to the graphics card in slices, as many in a frame as the limit of
//! bytes allows, so that a phone never needs longer than a frame for it.

use crate::{
    render_asset::RenderAssetBytesPerFrameLimiter,
    render_resource::Texture,
    renderer::{RenderDevice, RenderQueue},
};
use bevy_asset::AssetId;
use bevy_ecs::resource::Resource;
use bevy_image::Image;
use bevy_platform::collections::HashMap;
use wgpu::{
    util::TextureDataOrder, Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo,
    TextureAspect, TextureDimension, TextureUsages,
};

/// Smaller pictures go all at once.
const LARGE: usize = 1 << 20;

struct Started {
    texture: Texture,
    /// Where its bytes lie. Another place means that it is another picture by now.
    at: usize,
    next: usize,
}

/// The pictures that are not there completely yet.
#[derive(Resource, Default)]
pub struct Slices(HashMap<AssetId<Image>, Started>);

/// Some rows of one level of one layer.
#[derive(Debug, PartialEq)]
struct Slice {
    layer: u32,
    level: u32,
    y: u32,
    size: Extent3d,
    from: usize,
    to: usize,
    row: u32,
}

/// Everything in `image` in the order of its bytes. `None` when it does not come in blocks.
fn slices(image: &Image) -> Option<Vec<Slice>> {
    let d = &image.texture_descriptor;
    let block = d.format.block_copy_size(None)?;
    let (bw, bh) = d.format.block_dimensions();
    if d.dimension != TextureDimension::D2 {
        return None;
    }
    let (layers, levels) = (d.size.depth_or_array_layers, d.mip_level_count);
    let order = |i: u32| match image.data_order {
        TextureDataOrder::LayerMajor => (i / levels, i % levels),
        TextureDataOrder::MipMajor => (i % layers, i / layers),
    };
    let (mut out, mut from) = (Vec::new(), 0);
    for (layer, level) in (0..layers * levels).map(order) {
        let whole = |n: u32, b: u32| (n >> level).max(1).div_ceil(b);
        let (across, down) = (whole(d.size.width, bw), whole(d.size.height, bh));
        let row = across * block;
        // As many rows as fit into half of what counts as large.
        let most = (LARGE as u32 / 2 / row).max(1);
        for y in (0..down).step_by(most as usize) {
            let rows = most.min(down - y);
            let to = from + (row * rows) as usize;
            let size = Extent3d {
                width: across * bw,
                height: rows * bh,
                depth_or_array_layers: 1,
            };
            out.push(Slice { layer, level, y: y * bh, size, from, to, row });
            from = to;
        }
    }
    Some(out)
}

impl Slices {
    pub(super) fn forget(&mut self, id: AssetId<Image>) {
        self.0.remove(&id);
    }

    /// The texture, or `Err` when more of it has to follow in the next frame. `None` for pictures
    /// that go all at once.
    pub(super) fn send(
        &mut self,
        id: AssetId<Image>,
        image: &Image,
        device: &RenderDevice,
        queue: &RenderQueue,
        limit: &RenderAssetBytesPerFrameLimiter,
    ) -> Option<Result<Texture, ()>> {
        let data = image.data.as_ref().filter(|d| d.len() > LARGE && limit.limited())?;
        let all = slices(image).filter(|s| s.last().is_some_and(|s| s.to == data.len()))?;
        let at = data.as_ptr() as usize;
        if self.0.get(&id).is_none_or(|s| s.at != at) {
            let mut d = image.texture_descriptor.clone();
            d.usage |= TextureUsages::COPY_DST;
            self.0.insert(id, Started { texture: device.create_texture(&d), at, next: 0 });
        }
        let s = self.0.get_mut(&id)?;
        // At least one, so that it ends in any case.
        while let Some(p) = all.get(s.next) {
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &s.texture,
                    mip_level: p.level,
                    origin: Origin3d { x: 0, y: p.y, z: p.layer },
                    aspect: TextureAspect::All,
                },
                &data[p.from..p.to],
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(p.row),
                    rows_per_image: None,
                },
                p.size,
            );
            s.next += 1;
            limit.write_bytes(p.to - p.from);
            if limit.exhausted() {
                break;
            }
        }
        if s.next < all.len() {
            return Some(Err(()));
        }
        self.0.remove(&id).map(|s| Ok(s.texture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_asset::RenderAssetUsages;
    use wgpu::TextureFormat;

    fn image(format: TextureFormat, side: u32, layers: u32, levels: u32) -> Image {
        let mut i = Image::default();
        i.texture_descriptor.format = format;
        i.texture_descriptor.size = Extent3d { width: side, height: side, depth_or_array_layers: layers };
        i.texture_descriptor.mip_level_count = levels;
        i.asset_usage = RenderAssetUsages::RENDER_WORLD;
        i
    }

    /// Slices follow each other without a gap, none is large, and every level is whole.
    #[test]
    fn all_bytes_go_once() {
        for (format, bytes) in [
            (TextureFormat::Rgba8Unorm, 4 * 1024 * 1024 + 4 * 512 * 512),
            (TextureFormat::Bc7RgbaUnorm, 1024 * 1024 + 512 * 512),
        ] {
            let all = slices(&image(format, 1024, 3, 2)).unwrap();
            assert_eq!(all.last().unwrap().to, 3 * bytes);
            assert!(all.windows(2).all(|w| w[0].to == w[1].from));
            assert!(all.iter().all(|s| s.to - s.from <= LARGE / 2));
            let rows = |level| all.iter().filter(|s| s.layer == 1 && s.level == level).map(|s| s.size.height).sum::<u32>();
            assert_eq!([rows(0), rows(1)], [1024, 512]);
        }
    }

    /// The smallest levels of packed formats are still a block wide.
    #[test]
    fn small_levels_are_whole_blocks() {
        let all = slices(&image(TextureFormat::Bc7RgbaUnorm, 1024, 1, 11)).unwrap();
        let last = all.last().unwrap();
        assert_eq!((last.level, last.size.width, last.size.height, last.to - last.from), (10, 4, 4, 16));
    }
}
