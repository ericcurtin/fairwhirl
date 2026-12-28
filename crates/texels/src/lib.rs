// SPDX-License-Identifier: Apache-2.0
//! Pictures packed for the graphics chips of phones: ASTC blocks of 4 by 4 dots, a quarter
//! of the memory of plain ones, with every smaller level worked out beforehand.

mod block;
mod levels;

pub use levels::{chain, halve};

const MAGIC: &[u8; 4] = b"FWTX";
const HEAD: usize = 16;

/// A picture with all its levels, one after another.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub blocks: Vec<u8>,
}

/// The longest side a picture of the bundle may have on a phone. `use_` is `skin`, or `loose` for
/// one that is not part of a model.
pub fn most(file: &str, use_: &str) -> u32 {
    let folder = file.split('/').next().unwrap_or_default();
    match (folder, use_) {
        ("sky", _) => 4096,
        ("people", _) if file.contains("/fan_") || file.contains("/guest_") => 512,
        ("people", "skin") => 1024,
        ("plants", "loose") => 1024,
        ("rocks", _) => 1024,
        // All that one sees of a house far away.
        ("village", _) if file.contains("/painted_") => 1024,
        _ => 512,
    }
}

fn blocks(w: usize, h: usize) -> usize {
    w.div_ceil(4) * h.div_ceil(4)
}

/// Width and height of each level.
fn sizes(w: u32, h: u32, levels: u32) -> impl Iterator<Item = (usize, usize)> {
    (0..levels).map(move |l| ((w >> l).max(1) as usize, (h >> l).max(1) as usize))
}

impl Packed {
    /// Packs RGBA8. Graphics chips want sides that can be divided by 4. For `leaves` see [`chain`].
    pub fn new(px: &[u8], w: u32, h: u32, leaves: bool) -> Option<Self> {
        if w == 0 || h == 0 || !w.is_multiple_of(4) || !h.is_multiple_of(4) || px.len() != (w * h * 4) as usize {
            return None;
        }
        let (all, levels) = chain(px.to_vec(), w as usize, h as usize, leaves);
        let (mut out, mut from) = (vec![], 0);
        for (w, h) in sizes(w, h, levels) {
            let level = &all[from..from + w * h * 4];
            from += w * h * 4;
            for y in (0..h).step_by(4) {
                for x in (0..w).step_by(4) {
                    let dots = std::array::from_fn(|i| {
                        let at = ((y + i / 4).min(h - 1) * w + (x + i % 4).min(w - 1)) * 4;
                        [level[at], level[at + 1], level[at + 2], level[at + 3]]
                    });
                    out.extend(block::pack(&dots));
                }
            }
        }
        Some(Self { width: w, height: h, levels, blocks: out })
    }

    pub fn is(file: &[u8]) -> bool {
        file.starts_with(MAGIC)
    }

    pub fn read(file: &[u8]) -> Option<Self> {
        let head = file.get(..HEAD).filter(|h| h.starts_with(MAGIC))?;
        let num = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]) as u32;
        let (width, height, levels) = (num(4), num(6), num(8));
        let len: usize = sizes(width, height, levels.min(16)).map(|(w, h)| blocks(w, h) * 16).sum();
        let blocks = file.get(HEAD..).filter(|b| b.len() == len && len > 0)?.to_vec();
        Some(Self { width, height, levels, blocks })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for n in [self.width, self.height, self.levels, 0, 0, 0] {
            out.extend((n as u16).to_le_bytes());
        }
        out.extend(&self.blocks);
        out
    }

    /// All levels as RGBA8, for graphics cards that cannot read the blocks.
    pub fn plain(&self) -> Vec<u8> {
        let (mut out, mut from) = (vec![], 0);
        for (w, h) in sizes(self.width, self.height, self.levels) {
            let mut level = vec![0u8; w * h * 4];
            for y in (0..h).step_by(4) {
                for x in (0..w).step_by(4) {
                    let dots = block::unpack(self.blocks[from..from + 16].try_into().unwrap_or(&[0; 16]));
                    from += 16;
                    for (i, d) in dots.iter().enumerate() {
                        let (px, py) = (x + i % 4, y + i / 4);
                        if px < w && py < h {
                            level[(py * w + px) * 4..][..4].copy_from_slice(d);
                        }
                    }
                }
            }
            out.extend(level);
        }
        out
    }
}

/// Many pictures with their names in one file.
pub fn join(all: &[(String, Packed)]) -> Vec<u8> {
    let mut out = vec![];
    for (name, p) in all {
        let p = p.write();
        out.extend((name.len() as u32).to_le_bytes());
        out.extend((p.len() as u32).to_le_bytes());
        out.extend(name.bytes());
        out.extend(p);
    }
    out
}

/// What [`join`] wrote, if it is whole.
pub fn split(mut file: &[u8]) -> Option<Vec<(String, Packed)>> {
    let mut out = vec![];
    while !file.is_empty() {
        let num = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
        let (name, len) = (num(0)?, num(4)?);
        let rest = file.get(8..)?;
        let picture = rest.get(name..)?.get(..len)?;
        out.push((String::from_utf8(rest[..name].to_vec()).ok()?, Packed::read(picture)?));
        file = &rest[name + len..];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize, alpha: bool) -> Vec<u8> {
        let wave = |x: usize, y: usize, k: f32| (127.5 + 120.0 * ((x as f32 * k).sin() * (y as f32 * k * 0.7).cos())) as u8;
        (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [wave(x, y, 0.09), wave(y, x, 0.05), wave(x + y, y, 0.07), if alpha { wave(y, x, 0.11) } else { 255 }]
            })
            .collect()
    }

    fn off(a: &[u8], b: &[u8]) -> f64 {
        (a.iter().zip(b).map(|(a, b)| (*a as f64 - *b as f64).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
    }

    #[test]
    fn others_read_the_blocks_the_same_way() {
        for alpha in [false, true] {
            let px = picture(64, 32, alpha);
            let p = Packed::new(&px, 64, 32, true).unwrap();
            assert_eq!(p.levels, 7);
            assert_eq!(Packed::read(&p.write()).as_ref(), Some(&p));
            let own = p.plain();
            assert!(off(&own[..px.len()], &px) < 4.0, "{alpha}: {}", off(&own[..px.len()], &px));
            let mut other = vec![0u32; 64 * 32];
            texture2ddecoder::decode_astc(&p.blocks[..8 * 16 * 16], 64, 32, 4, 4, &mut other).unwrap();
            let other: Vec<u8> =
                other.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, (c >> 24) as u8]).collect();
            assert!(off(&own[..px.len()], &other) < 0.6, "{alpha}: {}", off(&own[..px.len()], &other));
        }
    }

    #[test]
    fn one_colour_stays_as_it_is() {
        for c in [[0, 0, 0, 255], [255, 255, 255, 255], [128, 128, 255, 255], [10, 200, 90, 0], [90, 14, 33, 120]] {
            let got = Packed::new(&c.repeat(64), 8, 8, true).unwrap().plain();
            let far = got.chunks(4).flat_map(|p| (0..4).map(move |i| p[i].abs_diff(c[i]))).max();
            assert!(far <= Some(2), "{c:?}: {:?}", &got[..4]);
        }
    }

    #[test]
    fn broken_files_are_refused() {
        let file = Packed::new(&picture(16, 16, false), 16, 16, true).unwrap().write();
        assert_eq!(Packed::read(&file[..file.len() - 1]), None);
        assert_eq!(Packed::read(b"FWTX"), None);
        assert!(Packed::new(&[0; 6 * 6 * 4], 6, 6, true).is_none());
    }
}
