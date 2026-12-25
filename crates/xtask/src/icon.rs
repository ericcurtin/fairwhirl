// SPDX-License-Identifier: Apache-2.0
//! Draws the app icon, a spinning ball with a swirl, and writes it in the
//! formats each system wants. No picture is kept in the repository.

use crate::Result;
use flate2::{Compression, Crc, write::ZlibEncoder};
use std::{
    f32::consts::{PI, TAU},
    io::Write,
    path::Path,
};

type V3 = [f32; 3];

/// Straight RGBA, 8 bits a channel, square.
#[derive(Clone)]
pub struct Picture {
    pub size: usize,
    pub px: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    /// Rounded tile.
    Tile,
    /// Square tile; the system cuts the corners.
    Full,
    /// Only the emblem, inside Android's safe circle.
    Emblem,
}

const SKY: [V3; 2] = [[0.10, 0.62, 0.80], [0.02, 0.24, 0.42]];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Dimple centres, spread evenly and tilted as if spinning.
fn dimples() -> Vec<V3> {
    const N: usize = 150;
    let (s, c) = 0.5f32.sin_cos();
    (0..N)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / N as f32;
            let (r, a) = ((1.0 - y * y).sqrt(), i as f32 * PI * (3.0 - 5f32.sqrt()));
            let (x, z) = (r * a.cos(), r * a.sin());
            [x * c - y * s, x * s + y * c, z]
        })
        .collect()
}

/// Colour and cover at a point, both axes from -1 to 1, y up.
fn paint(x: f32, y: f32, style: Style, dimples: &[V3]) -> (V3, f32) {
    let edge = match style {
        Style::Tile => {
            // A soft-cornered square.
            let q = |v: f32| (v.abs() - 0.62).max(0.0);
            1.0 - step(0.335, 0.345, q(x).hypot(q(y)))
        }
        Style::Full => 1.0,
        Style::Emblem => 0.0,
    };
    let mut col = mix(SKY[1], SKY[0], 0.5 + 0.5 * y - 0.12 * x);
    let mut cover = edge;
    let k = if style == Style::Emblem { 0.74 } else { 1.0 };
    let (x, y) = (x / k, y / k);
    let (r, rho, theta) = (0.50, x.hypot(y), y.atan2(x));

    // Two ribbons wind outwards from behind the ball and taper off.
    for (start, tone, reach) in [(2.5, [1.0, 0.45, 0.30], 0.30), (2.5 + PI, [1.0, 0.80, 0.25], 0.30)] {
        for turn in -1..=2 {
            let a = theta - start + turn as f32 * TAU;
            let t = a / 3.9;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let mid = r * 0.80 + (reach + r * 0.13) * t.powf(0.85);
            let half = 0.082 * (1.0 - t).powf(0.65) + 0.002;
            let on = 1.0 - step(half - 0.006, half + 0.006, (rho - mid).abs());
            let shade = mix(tone, [1.0; 3], 0.35 * step(-half, half, rho - mid));
            let c = on * step(0.0, 0.06, t);
            col = mix(col, shade, if cover > 0.0 { c } else { 1.0 });
            cover = cover.max(c * if style == Style::Tile { edge } else { 1.0 });
        }
    }

    let ball = 1.0 - step(r - 0.004, r + 0.004, rho);
    if ball > 0.0 {
        let (nx, ny) = (x / r, y / r);
        let n = [nx, ny, (1.0 - nx * nx - ny * ny).max(0.0).sqrt()];
        let light = [-0.48, 0.64, 0.60];
        let near = dimples.iter().map(|d| (dot(n, *d), *d)).fold((-1.0, n), |a, b| if b.0 > a.0 { b } else { a });
        // Inside a dimple the surface leans towards its middle.
        let gap = near.0.clamp(-1.0, 1.0).acos() / 0.118;
        let dent = 1.0 - step(0.78, 1.0, gap);
        let bent: V3 = std::array::from_fn(|i| n[i] + (near.1[i] - n[i]) * dent * 3.4);
        let len = dot(bent, bent).sqrt();
        let lit = dot(bent, light) / len;
        let base = mix([0.45, 0.56, 0.70], [1.0, 1.0, 0.99], 0.36 + 0.62 * lit);
        let rim = step(0.80, 1.0, rho / r);
        let shine = step(0.94, 1.0, dot(n, light)) * 0.2;
        let white = mix(mix(base, [0.30, 0.46, 0.64], 0.45 * rim), [1.0; 3], shine);
        col = mix(col, white, if cover > 0.0 { ball } else { 1.0 });
        cover = cover.max(ball);
    }
    (col, cover)
}

impl Picture {
    pub fn draw(size: usize, style: Style) -> Self {
        const SS: usize = 3;
        let spots = dimples();
        let mut px = Vec::with_capacity(size * size * 4);
        for i in 0..size * size {
            let (mut c, mut a) = ([0.0; 3], 0.0);
            for s in 0..SS * SS {
                let at = |v: usize, s: usize| (v as f32 + (s as f32 + 0.5) / SS as f32) / size as f32 * 2.0 - 1.0;
                let (col, cover) = paint(at(i % size, s % SS), -at(i / size, s / SS), style, &spots);
                a += cover;
                c = std::array::from_fn(|k| c[k] + col[k] * cover);
            }
            px.extend(c.map(|v| (v / a.max(1e-6) * 255.0 + 0.5) as u8));
            px.push((a / (SS * SS) as f32 * 255.0 + 0.5) as u8);
        }
        Self { size, px }
    }

    pub fn png(&self) -> Result<Vec<u8>> {
        let mut raw = Vec::with_capacity(self.px.len() + self.size);
        for row in self.px.chunks(self.size * 4) {
            raw.push(1); // each byte less the one a pixel before
            raw.extend((0..row.len()).map(|i| row[i].wrapping_sub(if i < 4 { 0 } else { row[i - 4] })));
        }
        let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
        z.write_all(&raw)?;
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |kind: &[u8; 4], data: &[u8]| {
            let mut crc = Crc::new();
            crc.update(kind);
            crc.update(data);
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(kind);
            out.extend(data);
            out.extend(crc.sum().to_be_bytes());
        };
        let n = (self.size as u32).to_be_bytes();
        chunk(b"IHDR", &[&n[..], &n[..], &[8, 6, 0, 0, 0]].concat());
        chunk(b"IDAT", &z.finish()?);
        chunk(b"IEND", &[]);
        Ok(out)
    }
}

/// Apple's icon file.
pub fn icns() -> Result<Vec<u8>> {
    let mut body = Vec::new();
    for (kind, size) in [(b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)] {
        let png = Picture::draw(size, Style::Tile).png()?;
        body.extend(kind);
        body.extend((png.len() as u32 + 8).to_be_bytes());
        body.extend(png);
    }
    Ok([&b"icns"[..], &(body.len() as u32 + 8).to_be_bytes(), &body].concat())
}

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn pad(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

/// One block of a Windows version record.
fn block(key: &str, value: &[u8], text: bool, inner: &[Vec<u8>]) -> Vec<u8> {
    let count = if text { value.len() / 2 } else { value.len() };
    let mut v = [[0, 0], (count as u16).to_le_bytes(), (text as u16).to_le_bytes()].concat();
    v.extend(wide(key));
    pad(&mut v);
    v.extend(value);
    for i in inner {
        pad(&mut v);
        v.extend(i);
    }
    let n = (v.len() as u16).to_le_bytes();
    v[..2].copy_from_slice(&n);
    v
}

fn version_record(version: &str) -> Vec<u8> {
    let n: Vec<u32> = version.split(['.', '-']).map(|p| p.parse().unwrap_or(0)).chain([0; 4]).take(3).collect();
    let (hi, lo) = (n[0] << 16 | n[1], n[2] << 16);
    let fixed: Vec<u8> =
        [0xFEEF_04BD, 0x1_0000, hi, lo, hi, lo, 0x3F, 0, 0x4_0004, 1, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    let words = [
        ("CompanyName", "Eric Curtin"),
        ("FileDescription", "Fairwhirl"),
        ("FileVersion", version),
        ("LegalCopyright", "Copyright 2026 Eric Curtin. Apache-2.0"),
        ("OriginalFilename", "fairwhirl.exe"),
        ("ProductName", "Fairwhirl"),
        ("ProductVersion", version),
    ];
    let table = block("040904B0", &[], true, &words.map(|(k, v)| block(k, &wide(v), true, &[])));
    let vars = block("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[]);
    block(
        "VS_VERSION_INFO",
        &fixed,
        false,
        &[block("StringFileInfo", &[], true, &[table]), block("VarFileInfo", &[], true, &[vars])],
    )
}

/// The icon as an `.ico` file, for the Windows installer.
pub fn ico() -> Result<Vec<u8>> {
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let mut head: Vec<u8> = [0, 1, sizes.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
    let mut body = Vec::new();
    for size in sizes {
        let png = Picture::draw(size, Style::Tile).png()?;
        head.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]); // 256 is written as 0
        head.extend((png.len() as u32).to_le_bytes());
        head.extend(((6 + sizes.len() * 16 + body.len()) as u32).to_le_bytes());
        body.extend(png);
    }
    head.extend(body);
    Ok(head)
}

/// A compiled Windows resource file with the icon and version. Linkers take it as it is.
pub fn res(version: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut add = |kind: u16, id: u16, data: &[u8]| {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes());
        out.extend([0xFFFF, kind, 0xFFFF, id, 0, 0, 0x1030, 0x0409, 0, 0, 0, 0].into_iter().flat_map(u16::to_le_bytes));
        out.extend(data);
        pad(&mut out);
    };
    add(0, 0, &[]);
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let mut group: Vec<u8> = [0, 1, sizes.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
    for (i, size) in sizes.into_iter().enumerate() {
        let png = Picture::draw(size, Style::Tile).png()?;
        let id = i as u16 + 1;
        add(3, id, &png);
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]); // 256 is written as 0
        group.extend((png.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    add(14, 1, &group);
    add(16, 1, &version_record(version));
    Ok(out)
}

/// `cargo xtask icons [DIR]`: to look at.
pub fn run(dir: &Path) -> Result {
    for (name, size, style) in [
        ("tile_1024", 1024, Style::Tile),
        ("tile_64", 64, Style::Tile),
        ("tile_32", 32, Style::Tile),
        ("tile_16", 16, Style::Tile),
        ("full_512", 512, Style::Full),
        ("emblem_432", 432, Style::Emblem),
    ] {
        crate::util::write(&dir.join(format!("{name}.png")), Picture::draw(size, style).png()?)?;
    }
    crate::util::write(&dir.join("fairwhirl.icns"), icns()?)?;
    println!("icons are in {}", dir.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_clear_corners_and_a_ball() {
        let p = Picture::draw(64, Style::Tile);
        assert_eq!(p.px[3], 0);
        let mid = &p.px[(32 * 64 + 32) * 4..][..4];
        assert!(mid[0] > 150 && mid[3] == 255, "{mid:?}");
        assert!(p.png().unwrap().starts_with(b"\x89PNG"));
    }

    #[test]
    fn resource_blocks_line_up() {
        let r = res("1.2.3").unwrap();
        let (mut at, mut kinds) = (0, Vec::new());
        while at < r.len() {
            let n = u32::from_le_bytes(r[at..at + 4].try_into().unwrap()) as usize;
            kinds.push(u16::from_le_bytes([r[at + 10], r[at + 11]]));
            at = (at + 32 + n).next_multiple_of(4);
        }
        assert_eq!((at, kinds), (r.len(), vec![0, 3, 3, 3, 3, 3, 3, 3, 14, 16]));
    }
}
