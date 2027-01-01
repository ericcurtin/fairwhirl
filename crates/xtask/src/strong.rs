// SPDX-License-Identifier: Apache-2.0
//! ASTC blocks by astcenc of ARM, which tries all layouts of a block and not only the two of
//! `texels/block.rs`. It takes minutes, and what it makes packs less well, so it is there for what is
//! seen from near: icons, faces, the ground at one's feet and plants. Nothing of it is in the game.

use ctt_astcenc::{Context, Flags, Preset, Profile, Swizzle, bindings::*, config_init};
use fairwhirl_texels::{Packed, chain};

/// Whether a picture of the bundle is worth it.
pub fn near(name: &str) -> bool {
    match name.split_once('/').map_or("", |n| n.0) {
        "ground" => true,
        "plants" => !name.contains("impostors"),
        // Clothes gain nothing one could see, for four more megabytes.
        "people" => name.contains("/face"),
        _ => false,
    }
}

/// The same as `Packed::new`. `plain` pictures are numbers and not colours.
pub fn pack(px: &[u8], w: u32, h: u32, leaves: bool, plain: bool) -> Option<Packed> {
    if w == 0 || h == 0 || !w.is_multiple_of(4) || !h.is_multiple_of(4) || px.len() != (w * h * 4) as usize {
        return None;
    }
    let profile = if plain { Profile::Ldr } else { Profile::LdrSrgb };
    // More than medium takes twice as long and wins a third of a decibel.
    let config = config_init(profile, 4, 4, 1, Preset::Medium, Flags::empty()).ok()?;
    let mut astc = Context::new(&config).ok()?;
    let (mut all, levels) = chain(px.to_vec(), w as usize, h as usize, leaves);
    let (mut blocks, mut from) = (vec![], 0);
    for l in 0..levels {
        let (w, h) = ((w >> l).max(1), (h >> l).max(1));
        let level = &mut all[from..from + (w * h * 4) as usize];
        from += level.len();
        let mut data = [level.as_mut_ptr().cast()];
        let mut image =
            astcenc_image { dim_x: w, dim_y: h, dim_z: 1, data_type: astcenc_type_ASTCENC_TYPE_U8, data: data.as_mut_ptr() };
        let mut out = vec![0; (w.div_ceil(4) * h.div_ceil(4) * 16) as usize];
        astc.compress(&mut image, Swizzle::IDENTITY, &mut out).ok()?;
        astc.compress_reset().ok()?;
        blocks.extend(out);
    }
    Some(Packed { width: w, height: h, levels, blocks })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_nearer_to_the_picture_and_others_can_read_it() {
        // An icon: dark rings on gold with a clear edge, where one line between two colours is not enough.
        let px: Vec<u8> = (0..64 * 64)
            .flat_map(|i| {
                let far = ((i % 64) as f32 - 31.5).hypot((i / 64) as f32 - 31.5);
                match () {
                    _ if far > 30.0 => [0, 0, 0, 0],
                    _ if far as u32 % 6 < 2 => [40, 60, 110, 255],
                    _ => [255, 200, 50, 255],
                }
            })
            .collect();
        let off = |p: &Packed| {
            let mut out = vec![0u32; 64 * 64];
            texture2ddecoder::decode_astc(&p.blocks[..16 * 16 * 16], 64, 64, 4, 4, &mut out).unwrap();
            let own = out.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, (c >> 24) as u8]);
            (own.zip(&px).map(|(a, b)| (a as f64 - *b as f64).powi(2)).sum::<f64>() / px.len() as f64).sqrt()
        };
        let (own, strong) = (Packed::new(&px, 64, 64, false).unwrap(), pack(&px, 64, 64, false, false).unwrap());
        assert_eq!((own.levels, own.blocks.len()), (strong.levels, strong.blocks.len()));
        assert!(off(&strong) < off(&own) * 0.6, "{} {}", off(&strong), off(&own));
        assert_eq!(Packed::read(&strong.write()), Some(strong));
    }

    #[test]
    fn only_what_is_near_gets_it() {
        for n in ["ground/fairway_c.jpg", "plants/tex/oak_bark_c.jpg", "people/face/juno_v2.png"] {
            assert!(near(n), "{n}");
        }
        for n in ["people/fan_05.glb", "people/saige_v7.glb", "plants/impostors.png", "rocks/cliff_a.glb", "sky/day_low.jpg"] {
            assert!(!near(n), "{n}");
        }
    }
}
