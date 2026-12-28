// SPDX-License-Identifier: Apache-2.0
//! What one sees of a model from all sides, in small pictures, to compare it with a simpler one.

/// A corner: its place, which way it faces, and its place in the picture with its own colour.
pub type Corner = ([f32; 3], [f32; 3], [f32; 5]);

pub struct Face {
    pub corners: [Corner; 3],
    /// Which part it belongs to.
    pub part: u16,
    pub both_sides: bool,
}

#[derive(Clone, Copy)]
struct Dot {
    deep: f32,
    part: u16,
    up: [f32; 3],
    paint: [f32; 5],
}

const NOTHING: Dot = Dot { deep: f32::MAX, part: u16::MAX, up: [0.0; 3], paint: [0.0; 5] };
/// A tear is seen at once, an outline that is a little off is not.
const TORN: f32 = 6.0;
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Pictures from around, from a little above and from below.
pub struct Album {
    views: Vec<Vec<Dot>>,
    size: f32,
    mid: [f32; 3],
    /// Side of a picture in dots.
    side: usize,
}

const VIEWS: usize = 14;

/// Draws into a picture, or into a new one.
fn draw<'a>(old: Option<&[Dot]>, faces: impl Iterator<Item = &'a Face>, way: usize, how: ([f32; 3], f32, usize)) -> Vec<Dot> {
    let mut out = old.map_or_else(|| vec![NOTHING; how.2 * how.2], <[Dot]>::to_vec);
    each(faces, way, how, |at, new| {
        if new.deep < out[at].deep {
            out[at] = new;
        }
    });
    out
}

/// How different two dots look, from 0 to 2.
fn unlike(a: &Dot, b: &Dot) -> f32 {
    let turned = 1.0 - dot(a.up, b.up) / (dot(a.up, a.up) * dot(b.up, b.up)).sqrt().max(1e-6);
    let moved = (a.paint[0] - b.paint[0]).hypot(a.paint[1] - b.paint[1]);
    let hue: f32 = (2..5).map(|c| (a.paint[c] - b.paint[c]).abs()).sum();
    (turned * 1.2).min(1.0) + (moved * 6.0).min(0.6) + (hue * 2.0).min(1.0)
}

/// Every dot of every face.
fn each<'a>(
    faces: impl Iterator<Item = &'a Face>,
    way: usize,
    (mid, size, side): ([f32; 3], f32, usize),
    mut put: impl FnMut(usize, Dot),
) {
    let (turn, tilt) = match way {
        0..8 => (way as f32 * 0.785, 0.1f32),
        8..12 => (way as f32 * 1.571 + 0.4, 0.7),
        _ => (way as f32 * 3.1, -0.4),
    };
    let ((s, c), (st, ct)) = (turn.sin_cos(), tilt.sin_cos());
    let (right, to) = ([c, 0.0, -s], [-s * ct, -st, -c * ct]);
    let up = [-s * st, ct, -c * st];
    let k = side as f32 / size;
    for f in faces {
        let p = f.corners.map(|(at, ..)| {
            let r = [at[0] - mid[0], at[1] - mid[1], at[2] - mid[2]];
            [(dot(r, right) / size + 0.5) * side as f32, (0.5 - dot(r, up) / size) * side as f32, dot(r, to) * k]
        });
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        // Faces run against the clock when one looks at their front, and here y points down.
        if area == 0.0 || (area > 0.0 && !f.both_sides) {
            continue;
        }
        let range = |a: usize| {
            let v = p.map(|p| p[a]);
            let (lo, hi) = (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max));
            (lo.max(0.0) as usize)..((hi + 1.0).clamp(0.0, side as f32) as usize)
        };
        for y in range(1) {
            for x in range(0) {
                let at = [x as f32 + 0.5, y as f32 + 0.5];
                let edge = |a: usize, b: usize| (p[b][0] - p[a][0]) * (at[1] - p[a][1]) - (at[0] - p[a][0]) * (p[b][1] - p[a][1]);
                let w = [edge(1, 2) / area, edge(2, 0) / area, edge(0, 1) / area];
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let deep = (0..3).map(|i| w[i] * p[i][2]).sum();
                let up = std::array::from_fn(|c| (0..3).map(|i| w[i] * f.corners[i].1[c]).sum());
                let paint = std::array::from_fn(|c| (0..3).map(|i| w[i] * f.corners[i].2[c]).sum());
                put(y * side + x, Dot { deep, part: f.part, up, paint });
            }
        }
    }
}

impl Album {
    pub fn new<'a>(side: usize, faces: impl Iterator<Item = &'a Face> + Clone) -> Self {
        let all = || faces.clone().flat_map(|f| f.corners.iter().map(|c| c.0));
        let ends: [(f32, f32); 3] =
            std::array::from_fn(|a| all().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[a]), h.max(p[a]))));
        let mid = ends.map(|(l, h)| (l + h) / 2.0);
        let size = ends.iter().map(|(l, h)| (h - l).powi(2)).sum::<f32>().sqrt().max(1e-6);
        let views = (0..VIEWS).map(|w| draw(None, faces.clone(), w, (mid, size, side))).collect();
        Self { views, size, mid, side }
    }

    /// The same pictures of a few faces.
    pub fn like<'a>(&self, faces: impl Iterator<Item = &'a Face> + Clone) -> Self {
        let how = (self.mid, self.size, self.side);
        Self { views: (0..VIEWS).map(|w| draw(None, faces.clone(), w, how)).collect(), ..*self }
    }

    /// What one would see if a piece were gone, in dots: something else behind it, or nothing at all.
    pub fn worth(&self, faces: &[Face]) -> std::collections::BTreeMap<u16, f32> {
        let mut out = std::collections::BTreeMap::new();
        for w in 0..VIEWS {
            let mut two = vec![[NOTHING; 2]; self.side * self.side];
            each(faces.iter(), w, (self.mid, self.size, self.side), |at, new| {
                let [near, far] = &mut two[at];
                if new.deep < near.deep {
                    if near.part != new.part {
                        *far = *near;
                    }
                    *near = new;
                } else if new.deep < far.deep && new.part != near.part {
                    *far = new;
                }
            });
            for [near, far] in two.iter().filter(|d| d[0].part != u16::MAX) {
                *out.entry(near.part).or_default() += if far.part == u16::MAX { 1.5 } else { unlike(near, far) };
            }
        }
        out
    }

    /// Whether anything of a part can be seen.
    pub fn shows(&self) -> std::collections::BTreeSet<u16> {
        self.views.iter().flatten().map(|d| d.part).collect()
    }

    /// How much one sees of the difference when these faces come to the `others`, as a share of all dots.
    pub fn apart<'a>(&self, others: &Self, faces: impl Iterator<Item = &'a Face> + Clone) -> f32 {
        let (mut off, mut all) = (0.0, 0.0f32);
        for (w, old) in self.views.iter().enumerate() {
            let new = draw(Some(&others.views[w]), faces.clone(), w, (self.mid, self.size, self.side));
            for (a, b) in old.iter().zip(new) {
                if a.part == u16::MAX && b.part == u16::MAX {
                    continue;
                }
                all += 1.0;
                off += if a.part != b.part && a.part != u16::MAX && b.part != u16::MAX {
                    // Something looks through what covered it.
                    TORN
                } else if a.part != b.part {
                    1.0
                } else {
                    unlike(a, &b)
                };
            }
        }
        off / all.max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square that looks towards +z.
    fn sheet(z: f32, side: f32, part: u16) -> Vec<Face> {
        let c = |x: f32, y: f32| ([x * side, y * side, z], [0.0, 0.0, 1.0], [0.0; 5]);
        let [a, b, d, e] = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
        [[a, b, d], [a, d, e]].map(|corners| Face { corners, part, both_sides: false }).into()
    }

    fn both(a: Vec<Face>, b: Vec<Face>) -> Vec<Face> {
        a.into_iter().chain(b).collect()
    }

    #[test]
    fn a_lining_that_shows_is_worse_than_a_smaller_edge() {
        let coat = both(sheet(0.1, 1.0, 0), sheet(0.0, 1.0, 1));
        let whole = Album::new(120, coat.iter());
        let none = whole.like([].iter());
        let apart = |f: Vec<Face>| whole.apart(&none, f.iter());
        assert_eq!(apart(both(sheet(0.1, 1.0, 0), sheet(0.0, 1.0, 1))), 0.0);
        let smaller = apart(both(sheet(0.1, 0.95, 0), sheet(0.0, 0.95, 1)));
        let torn = apart(both(sheet(0.1, 1.0, 0), sheet(0.2, 0.3, 1)));
        assert!(smaller > 0.0 && torn > smaller * 2.0, "{smaller} {torn}");
    }

    #[test]
    fn what_hides_is_worth_nothing() {
        let faces = both(sheet(0.1, 1.0, 0), sheet(0.0, 0.5, 1));
        let worth = Album::new(120, faces.iter()).worth(&faces);
        assert!(worth[&0] > 1000.0 && !worth.contains_key(&1), "{worth:?}");
    }
}
