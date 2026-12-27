// SPDX-License-Identifier: Apache-2.0
//! Heights as grids of whole numbers, and the land made of them.

use crate::files::{At, Heights, Raw};
use glam::DVec2;
use std::{fs, path::Path};

/// Catmull-Rom weights.
fn cubic(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [0.5 * (-t + 2.0 * t2 - t3), 0.5 * (2.0 - 5.0 * t2 + 3.0 * t3), 0.5 * (t + 4.0 * t2 - 3.0 * t3), 0.5 * (-t2 + t3)]
}

/// Heights on a grid, the first row in the south.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    /// The corner in the south west.
    pub corner: DVec2,
    pub step: DVec2,
    pub low: f64,
    /// Metres for one step in height.
    pub unit: f64,
    pub cells: Vec<u16>,
}

impl Grid {
    /// `at` gives the height of a place.
    pub fn new(corner: DVec2, step: f64, cols: usize, rows: usize, at: impl Fn(DVec2) -> f64 + Sync) -> Self {
        let mut all = vec![0.0; cols * rows];
        let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        let rows_each = rows.div_ceil(jobs * 4);
        let parts = std::sync::Mutex::new(all.chunks_mut(cols * rows_each).enumerate());
        let next = || parts.lock().ok()?.next();
        std::thread::scope(|s| {
            for _ in 0..jobs {
                s.spawn(|| {
                    while let Some((k, part)) = next() {
                        for (i, h) in part.iter_mut().enumerate() {
                            *h = at(corner + DVec2::new((i % cols) as f64, (k * rows_each + i / cols) as f64) * step);
                        }
                    }
                });
            }
        });
        let (low, high) = all.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        // Round numbers in the text file.
        let (low, high) = ((low * 10.0).floor() / 10.0, (high * 10.0).ceil() / 10.0 + 0.1);
        let unit = (high - low) / 65535.0;
        let cells = all.iter().map(|h| ((h - low) / unit).round() as u16).collect();
        Self { cols, rows, corner, step: DVec2::splat(step), low, unit, cells }
    }

    /// The same in steps of at least `unit` metres.
    pub fn coarser(mut self, unit: f64) -> Self {
        if self.unit < unit {
            let k = self.unit / unit;
            self.cells.iter_mut().for_each(|c| *c = (*c as f64 * k).round() as u16);
            self.unit = unit;
        }
        self
    }

    pub fn read(dir: &Path, r: &Raw) -> Result<Self, String> {
        let [cols, rows] = r.points;
        let bytes = fs::read(dir.join(&r.file)).map_err(|e| format!("heights/{}: {e}", r.file))?;
        if cols < 4 || rows < 4 || bytes.len() != cols * rows * 2 {
            return Err(format!(
                "heights/{} has {} bytes, but {cols} x {rows} points of 16 bits are {}",
                r.file,
                bytes.len(),
                cols * rows * 2
            ));
        }
        if !(r.high > r.low && r.size[0] > 0.0 && r.size[1] > 0.0) {
            return Err(format!("heights/heights.toml: size, low and high of {} make no sense", r.file));
        }
        let size = DVec2::from(r.size);
        let north = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>();
        Ok(Self {
            cols,
            rows,
            corner: DVec2::from(r.middle) - size * 0.5,
            step: size / DVec2::new((cols - 1) as f64, (rows - 1) as f64),
            low: r.low,
            unit: (r.high - r.low) / 65535.0,
            cells: north.chunks_exact(cols).rev().flatten().copied().collect(),
        })
    }

    pub fn write(&self, dir: &Path, file: &str) -> Result<Raw, String> {
        let bytes: Vec<u8> = self.cells.chunks_exact(self.cols).rev().flatten().flat_map(|v| v.to_le_bytes()).collect();
        let to = dir.join(file);
        to.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&to, bytes))
            .map_err(|e| format!("{file}: {e}"))?;
        let size = self.size();
        Ok(Raw {
            file: file.into(),
            points: [self.cols, self.rows],
            size: size.to_array(),
            low: self.low,
            high: self.low + self.unit * 65535.0,
            middle: (self.corner + size * 0.5).to_array(),
        })
    }

    pub fn size(&self) -> DVec2 {
        self.step * DVec2::new((self.cols - 1) as f64, (self.rows - 1) as f64)
    }
    /// Metres from the nearest edge, less than 0 outside.
    pub fn within(&self, p: DVec2) -> f64 {
        let q = p - self.corner;
        q.min(self.size() - q).min_element()
    }
    fn cell(&self, i: i64, j: i64) -> f64 {
        let (i, j) = (i.clamp(0, self.cols as i64 - 1) as usize, j.clamp(0, self.rows as i64 - 1) as usize);
        self.cells[j * self.cols + i] as f64
    }
    /// A smooth surface through the points. Beyond the edge it goes on level.
    pub fn height(&self, p: DVec2) -> f64 {
        let q = ((p - self.corner) / self.step).clamp(DVec2::ZERO, DVec2::new((self.cols - 1) as f64, (self.rows - 1) as f64));
        let c = q.floor();
        let (u, v) = (cubic(q.x - c.x), cubic(q.y - c.y));
        let row = |j: usize| (0..4).map(|i| u[i] * self.cell(c.x as i64 + i as i64 - 1, c.y as i64 + j as i64 - 1)).sum::<f64>();
        self.low + self.unit * (0..4).map(|j| v[j] * row(j)).sum::<f64>()
    }
}

/// All heights of a property.
#[derive(Clone, Debug, Default)]
pub struct Land {
    pub inner: Grid,
    pub outer: Option<Grid>,
    pub fine: Vec<Grid>,
}

impl Land {
    pub fn read(dir: &Path, h: &Heights, size: At) -> Result<Self, String> {
        if (h.inner.size[0] - size[0]).abs() > 0.01 || (h.inner.size[1] - size[1]).abs() > 0.01 {
            return Err(format!(
                "heights/heights.toml: inner is {} x {} m, course.toml says {} x {} m",
                h.inner.size[0], h.inner.size[1], size[0], size[1]
            ));
        }
        Ok(Self {
            inner: Grid::read(dir, &h.inner)?,
            outer: h.outer.as_ref().map(|r| Grid::read(dir, r)).transpose()?,
            fine: h.fine.iter().map(|r| Grid::read(dir, r)).collect::<Result<_, _>>()?,
        })
    }
    pub fn height(&self, p: DVec2) -> f64 {
        if let Some(g) = self.fine.iter().find(|g| g.within(p) > 0.5) {
            return g.height(p);
        }
        match &self.outer {
            Some(o) if self.inner.within(p) < 0.0 => o.height(p),
            _ => self.inner.height(p),
        }
    }
    /// Rise per metre to the east and to the north.
    pub fn slope(&self, p: DVec2) -> DVec2 {
        const E: f64 = 0.5;
        let d = |a: DVec2| (self.height(p + a * E) - self.height(p - a * E)) / (2.0 * E);
        DVec2::new(d(DVec2::X), d(DVec2::Y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_come_back_from_a_file_the_right_way_up() {
        let dir = std::env::temp_dir().join(format!("fairwhirl-heights-{}", std::process::id()));
        let g = Grid::new(DVec2::new(-20.0, -10.0), 0.5, 81, 41, |p| 3.0 + p.x * 0.05 + p.y * 0.2 + (p.x * 0.2).sin());
        let raw = g.write(&dir, "a.raw").unwrap();
        let bytes = fs::read(dir.join("a.raw")).unwrap();
        let got = Grid::read(&dir, &raw).unwrap();
        assert!(u16::from_le_bytes([bytes[0], bytes[1]]) > g.cells[0], "the north is higher and comes first");
        for p in [DVec2::new(1.3, 4.2), DVec2::new(-15.1, -9.0), DVec2::ZERO] {
            assert!((got.height(p) - (3.0 + p.x * 0.05 + p.y * 0.2 + (p.x * 0.2).sin())).abs() < 1e-3);
        }
        fs::write(dir.join("a.raw"), &bytes[2..]).unwrap();
        assert!(Grid::read(&dir, &raw).unwrap_err().contains("6640 bytes, but 81 x 41"));
        fs::remove_dir_all(&dir).ok();
    }
}
