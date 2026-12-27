// SPDX-License-Identifier: Apache-2.0
//! Smaller and smaller copies of a picture.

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

/// All levels one after another, and how many. With `leaves` whatever has holes keeps its density as
/// it shrinks. Icons and the like must not: they would turn pale.
///
/// The largest pictures have 64 MB, so there is no second copy of one on the way.
pub fn chain(base: Vec<u8>, w: usize, h: usize, leaves: bool) -> (Vec<u8>, u32) {
    let cutout = base.chunks_exact(4).any(|p| p[3] < 250);
    let want = if cutout { coverage(&base, 1.0) } else { 1.0 };
    let (mut lw, mut lh) = (w, h);
    let mut rest = 0;
    while lw > 1 || lh > 1 {
        (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
        rest += lw * lh * 4;
    }
    let mut all = base;
    all.reserve_exact(rest);
    let (mut level, mut lw, mut lh, mut n) = (vec![], w, h, 1);
    while lw > 1 || lh > 1 {
        level = halve(if n == 1 { &all } else { &level }, lw, lh, cutout);
        (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
        n += 1;
        if leaves && cutout && lw * lh > 16 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_has_every_level_and_keeps_leaves() {
        let mut px = vec![255u8; 64 * 32 * 4];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p[3] = if i % 4 == 0 { 255 } else { 0 };
        }
        let (all, n) = chain(px, 64, 32, true);
        assert_eq!(n, 7);
        let texels: usize = [64 * 32, 32 * 16, 16 * 8, 8 * 4, 4 * 2, 2, 1].iter().sum();
        assert_eq!(all.len(), texels * 4);
        assert!(coverage(&all[64 * 32 * 4..][..32 * 16 * 4], 1.0) > 0.2);
    }

    #[test]
    fn a_solid_shape_stays_solid_as_it_shrinks() {
        let mut px = vec![0u8; 32 * 32 * 4];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p[3] = if i % 32 < 16 { 255 } else { 0 };
        }
        let (all, _) = chain(px, 32, 32, false);
        let levels = [32 * 32, 16 * 16, 8 * 8, 4 * 4];
        for n in 1..levels.len() {
            let from: usize = levels[..n].iter().sum();
            assert_eq!(all[from * 4..][3], 255, "level {n}");
        }
    }
}
