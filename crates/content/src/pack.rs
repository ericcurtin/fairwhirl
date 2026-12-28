// SPDX-License-Identifier: Apache-2.0
//! A packed course: a ZIP with the text of the course, grids of heights in tiles, outlines, plants
//! and buildings. Written by the crate `fairwhirl-course`. Works from memory, without a system.

use crate::course::Course;
use alloc::{collections::BTreeMap, format, string::String, sync::Arc, vec, vec::Vec};
use glam::DVec2;

/// Goes up when an older program can no longer read what a newer one writes.
pub const FORMAT: u32 = 1;
/// Points along one side of a tile.
pub const SIDE: usize = 256;

/// Reads numbers one after the other, the low byte first.
pub struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.array::<1>()?[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.array().map(f32::from_le_bytes)
    }
    pub fn f64(&mut self) -> Option<f64> {
        self.array().map(f64::from_le_bytes)
    }
}

/// The one place where packed bytes are unpacked. They begin with the length they had.
pub fn unpack(data: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut b = Bytes(data);
    let full = b.u32()? as usize;
    if full > most {
        return None;
    }
    fairwhirl_pack::unpack(b.0, full).ok()
}

/// No single part of a course is larger than this.
const MOST: usize = 256 << 20;

fn crc(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        *t = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 });
    }
    !data.iter().fold(!0, |c, b| table[((c ^ *b as u32) & 255) as usize] ^ (c >> 8))
}

/// The entries of a ZIP.
fn unzip(file: &[u8], want: impl Fn(&str) -> bool) -> Option<BTreeMap<String, Arc<[u8]>>> {
    let end = (0..=file.len().checked_sub(22)?).rev().take(66_000).find(|i| file[*i..].starts_with(b"PK\x05\x06"))?;
    let mut e = Bytes(&file[end + 10..]);
    let (n, _, at) = (e.u16()?, e.u32()?, e.u32()? as usize);
    let mut out = BTreeMap::new();
    let mut dir = Bytes(file.get(at..end)?);
    for _ in 0..n {
        let h = dir.take(46).filter(|h| h.starts_with(b"PK\x01\x02"))?;
        let [method, name, extra, note] = [10, 28, 30, 32].map(|i| u16::from_le_bytes([h[i], h[i + 1]]) as usize);
        let [sum, packed, full, from] = [16, 20, 24, 42].map(|i| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]));
        let name = String::from_utf8_lossy(dir.take(name)?).into_owned();
        dir.take(extra + note)?;
        if !want(&name) {
            continue;
        }
        let l = file.get(from as usize..)?.get(..30)?;
        let skip = 30 + [26, 28].map(|i| u16::from_le_bytes([l[i], l[i + 1]]) as usize).iter().sum::<usize>();
        let data = file.get(from as usize + skip..)?.get(..packed as usize)?;
        // The ZIP is only the shell: what lies in it is packed by ourselves.
        if method != 0 || data.len() != full as usize || crc(data) != sum {
            return None;
        }
        out.insert(name, data.into());
    }
    Some(out)
}

/// A piece of a grid of whole numbers. The first row is in the south.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub corner: DVec2,
    pub step: f64,
    pub low: f64,
    pub unit: f64,
    pub cells: Vec<u16>,
}

/// Catmull-Rom weights.
pub fn cubic(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [0.5 * (-t + 2.0 * t2 - t3), 0.5 * (2.0 - 5.0 * t2 + 3.0 * t3), 0.5 * (t + 4.0 * t2 - 3.0 * t3), 0.5 * (-t2 + t3)]
}

impl Grid {
    /// Metres from the nearest edge, less than 0 outside.
    pub fn within(&self, p: DVec2) -> f64 {
        let q = p - self.corner;
        let size = DVec2::new((self.cols - 1) as f64, (self.rows - 1) as f64) * self.step;
        q.min(size - q).min_element()
    }
    fn cell(&self, i: i64, j: i64) -> f64 {
        let (i, j) = (i.clamp(0, self.cols as i64 - 1) as usize, j.clamp(0, self.rows as i64 - 1) as usize);
        self.cells[j * self.cols + i] as f64
    }
    fn find(&self, p: DVec2) -> (DVec2, DVec2) {
        let top = DVec2::new((self.cols - 1) as f64, (self.rows - 1) as f64);
        let q = ((p - self.corner) / self.step).max(DVec2::ZERO).min(top);
        (q.floor(), q - q.floor())
    }
    /// A smooth surface through the points. Beyond the edge it goes on as it was there.
    pub fn smooth(&self, p: DVec2) -> f64 {
        let (c, f) = self.find(p);
        let (i, j) = (c.x as usize, c.y as usize);
        let (u, v) = (cubic(f.x), cubic(f.y));
        let mut sum = 0.0;
        if i > 0 && j > 0 && i + 2 < self.cols && j + 2 < self.rows {
            for (b, v) in v.iter().enumerate() {
                let row = &self.cells[(j + b - 1) * self.cols + i - 1..][..4];
                sum += v * (u[0] * row[0] as f64 + u[1] * row[1] as f64 + u[2] * row[2] as f64 + u[3] * row[3] as f64);
            }
        } else {
            for (b, v) in v.iter().enumerate() {
                let y = j as i64 + b as i64 - 1;
                sum += v * u.iter().enumerate().map(|(a, u)| u * self.cell(i as i64 + a as i64 - 1, y)).sum::<f64>();
            }
        }
        self.low + self.unit * sum
    }
    /// Straight between the points.
    pub fn straight(&self, p: DVec2) -> f64 {
        let (c, f) = self.find(p);
        let (i, j) = (c.x as i64, c.y as i64);
        let row = |j: i64| self.cell(i, j) * (1.0 - f.x) + self.cell(i + 1, j) * f.x;
        self.low + self.unit * (row(j) * (1.0 - f.y) + row(j + 1) * f.y)
    }
}

/// A grid in packed tiles, so that a hole unpacks only what lies around it.
#[derive(Clone, Debug)]
pub struct Tiles {
    /// All but the cells.
    head: Grid,
    /// Where each tile begins and ends.
    index: Vec<(usize, usize)>,
    data: Arc<[u8]>,
}

impl Tiles {
    pub fn open(data: Arc<[u8]>) -> Option<Self> {
        let mut b = Bytes(&data);
        let (cols, rows) = (b.u32()? as usize, b.u32()? as usize);
        let v = [b.f64()?, b.f64()?, b.f64()?, b.f64()?, b.f64()?];
        let n = cols.div_ceil(SIDE) * rows.div_ceil(SIDE);
        if !(2..40_000).contains(&cols) || !(2..40_000).contains(&rows) || v.iter().any(|v| !v.is_finite()) || v[2] <= 0.0 {
            return None;
        }
        let ends = (0..n).map(|_| b.u32().map(|v| v as usize)).collect::<Option<Vec<_>>>()?;
        let first = data.len() - b.0.len();
        let index: Vec<_> = (0..n).map(|i| (first + if i > 0 { ends[i - 1] } else { 0 }, first + ends[i])).collect();
        if index.iter().any(|(a, b)| a > b || *b > data.len()) {
            return None;
        }
        let head = Grid { cols, rows, corner: DVec2::new(v[0], v[1]), step: v[2], low: v[3], unit: v[4], cells: vec![] };
        Some(Self { head, index, data })
    }

    /// The points from one corner to another, as far as there are any.
    pub fn window(&self, low: DVec2, high: DVec2) -> Option<Grid> {
        let h = &self.head;
        let top = DVec2::new((h.cols - 1) as f64, (h.rows - 1) as f64);
        let at = |p: DVec2| ((p - h.corner) / h.step).max(DVec2::ZERO).min(top);
        let (a, b) = (at(low).floor(), at(high).ceil());
        let (i0, j0, i1, j1) = (a.x as usize, a.y as usize, b.x as usize, b.y as usize);
        let (cols, rows) = (i1 - i0 + 1, j1 - j0 + 1);
        let mut cells = vec![0u16; cols * rows];
        let across = h.cols.div_ceil(SIDE);
        // Tiles are unpacked side by side.
        let (wide, high) = (i1 / SIDE - i0 / SIDE + 1, j1 / SIDE - j0 / SIDE + 1);
        let side = |ti: usize, tj: usize| ((h.cols - ti * SIDE).min(SIDE), (h.rows - tj * SIDE).min(SIDE));
        let mut tiles = vec![None; wide * high];
        let one = |k: usize| {
            let (ti, tj) = (i0 / SIDE + k % wide, j0 / SIDE + k / wide);
            let (from, to) = self.index[tj * across + ti];
            let (w, n) = side(ti, tj);
            unfold(&self.data[from..to], w, n)
        };
        crate::terrain::fill(&mut tiles, 1, |_, k| one(k));
        for tj in j0 / SIDE..=j1 / SIDE {
            for ti in i0 / SIDE..=i1 / SIDE {
                let (w, n) = side(ti, tj);
                let tile = tiles[(tj - j0 / SIDE) * wide + ti - i0 / SIDE].take()?;
                for j in (tj * SIDE).max(j0)..(tj * SIDE + n).min(j1 + 1) {
                    let (x0, x1) = ((ti * SIDE).max(i0), (ti * SIDE + w).min(i1 + 1));
                    let row = &tile[(j - tj * SIDE) * w..][x0 - ti * SIDE..x1 - ti * SIDE];
                    cells[(j - j0) * cols + x0 - i0..][..row.len()].copy_from_slice(row);
                }
            }
        }
        Some(Grid { cols, rows, corner: h.corner + DVec2::new(i0 as f64, j0 as f64) * h.step, cells, ..h.clone() })
    }
    pub fn whole(&self) -> Option<Grid> {
        self.window(DVec2::MIN, DVec2::MAX)
    }
}

/// Turns the packed differences of a tile into its numbers.
fn unfold(data: &[u8], w: usize, n: usize) -> Option<Vec<u16>> {
    let b = unpack(data, w * n * 2).filter(|b| b.len() == w * n * 2)?;
    let (low, high) = b.split_at(w * n);
    let mut out = vec![0u16; w * n];
    for k in 0..w * n {
        let z = u16::from_le_bytes([low[k], high[k]]);
        let diff = (z >> 1) ^ (z & 1).wrapping_neg();
        out[k] = guess(&out, w, k).wrapping_add(diff);
    }
    Some(out)
}

/// What a point is likely to be, from its neighbours before it. The writer uses the same.
pub fn guess(v: &[u16], w: usize, k: usize) -> u16 {
    match (!k.is_multiple_of(w), k >= w) {
        (true, true) => v[k - 1].wrapping_add(v[k - w]).wrapping_sub(v[k - w - 1]),
        (true, false) => v[k - 1],
        (false, true) => v[k - w],
        _ => 0,
    }
}

/// What an outline is for the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Field {
    Fairway,
    Green,
    Bunker,
    Tee,
    Path,
    /// Sea and ponds.
    Water,
    Beach,
    /// Outside of it a ball is out of bounds.
    Bounds,
    /// Bare rock.
    Rock,
    /// White water.
    Surf,
    /// The ground past the rough.
    Waste,
}

impl Field {
    pub const ALL: [Field; 11] = [
        Field::Fairway,
        Field::Green,
        Field::Bunker,
        Field::Tee,
        Field::Path,
        Field::Water,
        Field::Beach,
        Field::Bounds,
        Field::Rock,
        Field::Surf,
        Field::Waste,
    ];
    /// These are known on the whole property, not only round the hole.
    pub(crate) fn wide(self) -> bool {
        matches!(self, Field::Beach | Field::Rock | Field::Surf | Field::Waste)
    }
}

/// An outline on the property. Rings inside others are gaps.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub field: Field,
    /// Height of the water. 0 is the sea.
    pub level: f64,
    pub rings: Vec<Vec<DVec2>>,
}

fn outlines(data: &[u8]) -> Option<Vec<Outline>> {
    let mut b = Bytes(data);
    let n = b.u32()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let field = *Field::ALL.get(b.u8()? as usize)?;
        let level = f64::from(b.f32()?);
        let mut rings = Vec::new();
        for _ in 0..b.u16()? {
            let count = b.u32()?;
            let ring = (0..count).map(|_| Some(DVec2::new(f64::from(b.i32()?), f64::from(b.i32()?)) / 100.0));
            rings.push(ring.collect::<Option<Vec<_>>>()?);
        }
        out.push(Outline { field, level, rings });
    }
    Some(out)
}

/// A plant or a building where it stands: name, east and north, turn or heading in degrees, scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: u16,
    pub at: DVec2,
    pub turn: f64,
    pub scale: f64,
    /// A ball notices it.
    pub solid: bool,
}

fn things(data: &[u8]) -> Option<(Vec<String>, Vec<Thing>)> {
    let mut b = Bytes(data);
    let names = (0..b.u16()?)
        .map(|_| {
            let n = b.u8()? as usize;
            Some(String::from_utf8_lossy(b.take(n)?).into_owned())
        })
        .collect::<Option<Vec<_>>>()?;
    let n = b.u32()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let name = b.u16()?;
        let at = DVec2::new(f64::from(b.i32()?), f64::from(b.i32()?)) / 100.0;
        let (turn, scale) = (f64::from(b.u16()?) * 360.0 / 65536.0, f64::from(b.u16()?) / 1000.0);
        let solid = b.u8()? & 1 == 1;
        if name as usize >= names.len() {
            return None;
        }
        out.push(Thing { name, at, turn, scale, solid });
    }
    Some((names, out))
}

/// Grids of the whole property, coarse: 4 m apart on it and 8 m around it.
#[derive(Clone, Debug, Default)]
pub struct Wide {
    pub height: Grid,
    /// Metres inland, less than 0 at sea.
    pub shore: Grid,
}

/// A packed course in memory.
#[derive(Clone, Debug)]
pub struct Pack {
    pub course: Course,
    pub inner: Tiles,
    pub fine: Vec<Tiles>,
    pub near: Wide,
    /// Metres to the nearest mown grass or sand, on the property.
    pub mown: Grid,
    pub far: Option<Wide>,
    pub outlines: Vec<Outline>,
    /// Those of them that every hole asks for, sorted by place.
    pub(crate) wide: Vec<crate::baked::Edges>,
    pub plants: (Vec<String>, Vec<Thing>),
    pub buildings: (Vec<String>, Vec<Thing>),
}

const BROKEN: &str = "this course file is damaged";

/// A packed course as it stands on the shelf: its file, and the names of what grows and stands there. The
/// land is only unpacked when a hole of it is played.
#[derive(Clone)]
pub struct Packed {
    file: Source,
    pub plants: Arc<[String]>,
    pub buildings: Arc<[String]>,
}

#[derive(Clone)]
pub enum Source {
    Bytes(Arc<[u8]>),
    #[cfg(feature = "std")]
    File(Arc<std::path::Path>),
}

impl Source {
    fn read(&self) -> Result<Arc<[u8]>, String> {
        match self {
            Self::Bytes(b) => Ok(b.clone()),
            #[cfg(feature = "std")]
            Self::File(f) => std::fs::read(f).map(Into::into).map_err(|e| format!("{}: {e}", f.display())),
        }
    }
    #[cfg(feature = "std")]
    fn same(&self, o: &Self) -> bool {
        match (self, o) {
            (Self::Bytes(a), Self::Bytes(b)) => Arc::ptr_eq(a, b),
            (Self::File(a), Self::File(b)) => a == b,
            _ => false,
        }
    }
}

impl core::fmt::Debug for Packed {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str("Packed")
    }
}

impl Packed {
    /// The course without its land, quickly.
    pub fn look(file: Source) -> Result<(Course, Self), String> {
        let bytes = file.read()?;
        let all = unzip(&bytes, |n| ["format.txt", "course.ron", "plants.bin", "buildings.bin"].contains(&n)).ok_or(BROKEN)?;
        let course = course(&all)?;
        let names = |n: &str| Some(things(&unpack(all.get(n)?, MOST)?)?.0.into());
        let (plants, buildings) = (names("plants.bin").ok_or(BROKEN)?, names("buildings.bin").ok_or(BROKEN)?);
        Ok((course, Self { file, plants, buildings }))
    }

    /// Something of the folder `art/` in the file.
    pub fn art(&self, name: &str) -> Option<Vec<u8>> {
        unpack(unzip(&self.file.read().ok()?, |n| n == name)?.get(name)?, MOST)
    }

    /// The land. Of all courses only that of the last one stays in memory.
    #[cfg(feature = "std")]
    pub fn land(&self) -> Result<Arc<Pack>, String> {
        static LAST: std::sync::Mutex<Option<(Source, Arc<Pack>)>> = std::sync::Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, p)) = &*last
            && s.same(&self.file)
        {
            return Ok(p.clone());
        }
        *last = None;
        let p = Arc::new(Pack::open(&self.file.read()?)?);
        *last = Some((self.file.clone(), p.clone()));
        Ok(p)
    }
    #[cfg(not(feature = "std"))]
    pub fn land(&self) -> Result<Arc<Pack>, String> {
        Ok(Arc::new(Pack::open(&self.file.read()?)?))
    }
}

/// The text of the course, if this program can read it.
fn course(all: &BTreeMap<String, Arc<[u8]>>) -> Result<Course, String> {
    let get = |n: &str| all.get(n).ok_or_else(|| format!("{BROKEN}: {n} is missing"));
    let format = get("format.txt")?;
    let format: u32 = core::str::from_utf8(format).ok().and_then(|t| t.trim().parse().ok()).ok_or(BROKEN)?;
    if format > FORMAT {
        return Err("this course needs a newer version of the game".into());
    }
    let text = unpack(get("course.ron")?, MOST).ok_or(BROKEN)?;
    let course = crate::course::load(core::str::from_utf8(&text).map_err(|_| BROKEN)?)?;
    if course.holes.iter().any(|h| h.place.is_none()) {
        return Err(BROKEN.into());
    }
    Ok(course)
}

impl Pack {
    /// Opens the bytes of a file. Pictures and models in it are left alone.
    pub fn open(file: &[u8]) -> Result<Self, String> {
        let all = unzip(file, |n| !n.starts_with("art/")).ok_or(BROKEN)?;
        let get = |n: &str| all.get(n).cloned().ok_or_else(|| format!("{BROKEN}: {n} is missing"));
        let open = |n: &str| unpack(&get(n)?, MOST).ok_or_else(|| format!("{BROKEN}: {n}"));
        let tiles = |n: &str| Tiles::open(get(n)?).ok_or_else(|| format!("{BROKEN}: {n}"));
        let whole = |n: &str| tiles(n)?.whole().ok_or_else(|| format!("{BROKEN}: {n}"));
        let wide = |n: &str| {
            Ok::<_, String>(Wide { height: whole(&format!("{n}-height.tiles"))?, shore: whole(&format!("{n}-shore.tiles"))? })
        };
        let list = |n: &str| things(&open(n)?).ok_or_else(|| format!("{BROKEN}: {n}"));
        let (inner, outlines) = (tiles("inner.tiles")?, outlines(&open("outlines.bin")?).ok_or(BROKEN)?);
        Ok(Self {
            course: course(&all)?,
            wide: crate::baked::wide(&outlines, inner.bounds()),
            inner,
            fine: all.keys().filter(|k| k.starts_with("fine/")).map(|k| tiles(k)).collect::<Result<_, _>>()?,
            near: wide("near")?,
            mown: whole("near-mown.tiles")?,
            far: if all.contains_key("far-height.tiles") { Some(wide("far")?) } else { None },
            outlines,
            plants: list("plants.bin")?,
            buildings: list("buildings.bin")?,
        })
    }
}

impl Tiles {
    /// Corners of what it covers.
    pub fn bounds(&self) -> (DVec2, DVec2) {
        let h = &self.head;
        (h.corner, h.corner + DVec2::new((h.cols - 1) as f64, (h.rows - 1) as f64) * h.step)
    }
}
