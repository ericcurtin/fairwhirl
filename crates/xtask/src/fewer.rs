// SPDX-License-Identifier: Apache-2.0
//! Models with fewer triangles that still look like themselves: nothing is torn, no part gets lost,
//! and faces, hands and hems keep most of what they had.

use crate::{phone::Model, seen::Face};
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter, simplify_with_attributes_and_locks};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A part of a model as lists of numbers.
pub struct Shape {
    pub index: Vec<u32>,
    pub at: Vec<[f32; 3]>,
    /// Which way each corner faces, its place in the picture and its colour.
    paint: Vec<[f32; 8]>,
    /// Corners of faces and hands.
    dear: Vec<bool>,
}

/// Bones of what people look at.
const DEAR: [&str; 9] = ["head", "eye_", "hand_", "index_", "middle_", "ring_", "pinky_", "thumb_", "neck_"];
/// Metres: what is thinner is a bar from far away, and what is smaller is not seen at all.
const SLENDER: f32 = 0.35;
const TINY: f32 = 0.06;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The way in which points lie farthest apart, the second one, and what is left. A right-handed set.
fn main_axes(at: &[[f32; 3]]) -> [[f32; 3]; 3] {
    let n = at.len().max(1) as f32;
    let mid: [f32; 3] = std::array::from_fn(|k| at.iter().map(|p| p[k]).sum::<f32>() / n);
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |v: [f32; 3]| {
        let l = dot(v, v).sqrt();
        if l > 1e-9 { Some(v.map(|x| x / l)) } else { None }
    };
    let main = |not: Option<[f32; 3]>| {
        let flat = |v: [f32; 3]| not.map_or(v, |a| std::array::from_fn(|k| v[k] - a[k] * dot(v, a)));
        let rel: Vec<[f32; 3]> = at.iter().map(|p| flat(std::array::from_fn(|k| p[k] - mid[k]))).collect();
        let mut way = rel.iter().copied().max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b))).unwrap_or_default();
        for _ in 0..24 {
            let next = rel.iter().fold([0.0; 3], |s, r| std::array::from_fn(|k| s[k] + r[k] * dot(*r, way)));
            way = unit(next).unwrap_or(way);
        }
        unit(way)
    };
    let a = main(None).unwrap_or([0.0, 1.0, 0.0]);
    let side = if a[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let b = main(Some(a)).or_else(|| unit(cross(a, side))).unwrap_or(side);
    [a, b, cross(a, b)]
}

/// So many triangles stay of every separate piece.
const LEAST: usize = 12;
/// The same for one of many, such as a strand of hair.
const STRAND: usize = 4;

/// What must not change when triangles go: which way a face looks, its picture, hems and faces.
pub struct Way {
    up: f32,
    uv: f32,
    hems: bool,
    faces: bool,
    /// Corners may come together where two sides meet at an edge.
    loose: bool,
}

/// None of them is the best one for every part, so all are tried.
pub const WAYS: [Way; 9] = [
    Way { up: 0.4, uv: 1.0, hems: false, faces: false, loose: false },
    Way { up: 0.4, uv: 1.0, hems: false, faces: true, loose: false },
    Way { up: 0.1, uv: 0.3, hems: false, faces: false, loose: false },
    Way { up: 0.4, uv: 1.0, hems: true, faces: false, loose: false },
    Way { up: 0.1, uv: 0.3, hems: true, faces: false, loose: false },
    Way { up: 0.05, uv: 0.05, hems: true, faces: true, loose: false },
    Way { up: 0.4, uv: 1.0, hems: false, faces: false, loose: true },
    Way { up: 0.1, uv: 0.3, hems: false, faces: false, loose: true },
    Way { up: 0.02, uv: 0.05, hems: false, faces: false, loose: true },
];

impl Shape {
    pub fn of(m: &Model, p: &Value, index: Vec<u32>) -> Option<Self> {
        let a = &p["attributes"];
        let at: Vec<[f32; 3]> = m.floats(&a["POSITION"])?;
        let up: Vec<[f32; 3]> = m.floats(&a["NORMAL"]).unwrap_or_else(|| vec![[0.0; 3]; at.len()]);
        let uv: Vec<[f32; 2]> = m.floats(&a["TEXCOORD_0"]).unwrap_or_else(|| vec![[0.0; 2]; at.len()]);
        let hue = m.colours(&a["COLOR_0"]).unwrap_or_else(|| vec![[1.0; 3]; at.len()]);
        let paint = up.iter().zip(&uv).zip(&hue).map(|((n, t), c)| [n[0], n[1], n[2], t[0], t[1], c[0], c[1], c[2]]).collect();
        let dear =
            m.bones(a).map_or(vec![false; at.len()], |b| b.iter().map(|b| DEAR.iter().any(|d| b.starts_with(d))).collect());
        Some(Self { index, at, paint, dear })
    }

    /// Triangles that hang together, by the places of their corners.
    pub fn pieces(&self) -> Vec<Vec<u32>> {
        let mut same = BTreeMap::new();
        let spot: Vec<usize> = self.at.iter().enumerate().map(|(i, p)| *same.entry(p.map(f32::to_bits)).or_insert(i)).collect();
        let mut up: Vec<usize> = (0..self.at.len()).collect();
        fn top(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        for t in self.index.chunks_exact(3) {
            let a = top(&mut up, spot[t[0] as usize]);
            for c in &t[1..] {
                let b = top(&mut up, spot[*c as usize]);
                up[b] = a;
            }
        }
        let mut all = BTreeMap::<usize, Vec<u32>>::new();
        for t in self.index.chunks_exact(3) {
            all.entry(top(&mut up, spot[t[0] as usize])).or_default().extend(t);
        }
        all.into_values().collect()
    }

    /// Slender pieces as bars with four sides, and none of the tiny ones: for what is seen from far away.
    /// Returns the corners that moved.
    pub fn bars(&mut self) -> Vec<(usize, [f32; 3])> {
        let (mut moved, mut left) = (vec![], vec![]);
        for p in self.pieces() {
            let own: Vec<usize> = p.iter().map(|i| *i as usize).collect::<BTreeSet<_>>().into_iter().collect();
            let axes = main_axes(&own.iter().map(|i| self.at[*i]).collect::<Vec<_>>());
            let ends = axes.map(|a| {
                let all = own.iter().map(|i| dot(self.at[*i], a));
                all.fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)))
            });
            let [long, wide, _] = ends.map(|(l, h)| h - l);
            if long < TINY {
                continue;
            }
            if wide > SLENDER || long < wide * 2.0 || p.len() <= 24 || own.len() < 8 {
                left.extend(p);
                continue;
            }
            let mut free = own;
            let corner: [u32; 8] = std::array::from_fn(|c| {
                let to: [f32; 3] = std::array::from_fn(|k| {
                    (0..3).map(|a| axes[a][k] * if c >> a & 1 == 0 { ends[a].0 } else { ends[a].1 }).sum()
                });
                let far = |i: &usize| (0..3).map(|k| (self.at[*i][k] - to[k]).powi(2)).sum::<f32>();
                let n = (0..free.len()).min_by(|a, b| far(&free[*a]).total_cmp(&far(&free[*b]))).unwrap_or(0);
                let i = free.swap_remove(n);
                moved.push((i, to));
                i as u32
            });
            // Around the long way, both ends open. The third axis is made so that these faces look outwards.
            for (a, b) in [(0, 2), (2, 6), (6, 4), (4, 0)] {
                let [a, b, c, d] = [a, b, a + 1, b + 1].map(|n: usize| corner[n]);
                left.extend([a, b, d, a, d, c]);
            }
        }
        for (i, to) in &moved {
            self.at[*i] = *to;
        }
        self.index = left;
        moved
    }

    /// The triangles with the number of the piece that each belongs to, from `first` on.
    pub fn faces(
        &self,
        first: usize,
        place: &impl Fn([f32; 3], bool) -> [f32; 3],
        both_sides: bool,
        few: &[Vec<u32>],
    ) -> Vec<Face> {
        let corner = |i: &u32| {
            let (at, p) = (self.at[*i as usize], self.paint[*i as usize]);
            (place(at, true), place([p[0], p[1], p[2]], false), [p[3], p[4], p[5], p[6], p[7]])
        };
        let one = |(k, p): (usize, &Vec<u32>)| {
            p.chunks_exact(3)
                .map(|t| Face { corners: [corner(&t[0]), corner(&t[1]), corner(&t[2])], part: (first + k) as u16, both_sides })
                .collect::<Vec<_>>()
        };
        few.iter().enumerate().flat_map(one).collect()
    }

    /// About `keep` of the triangles of each piece.
    pub fn fewer(&self, pieces: &[Vec<u32>], keep: f32, way: &Way) -> Vec<Vec<u32>> {
        let flags: Vec<_> =
            (self.dear.iter()).map(|d| if *d && way.faces { SimplifyVertex::Priority } else { SimplifyVertex::None }).collect();
        let place: Vec<u8> = self.at.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        let paint: Vec<f32> = self.paint.iter().flatten().copied().collect();
        let tune = [way.up, way.up, way.up, way.uv, way.uv, 0.6, 0.6, 0.6];
        let least = if pieces.len() > 99 { STRAND } else { LEAST };
        let hems = if way.hems { SimplifyOptions::LockBorder } else { SimplifyOptions::None };
        let loose = if way.loose { SimplifyOptions::Permissive } else { SimplifyOptions::None };
        let one = |p: &Vec<u32>| {
            let n = ((p.len() as f32 / 3.0 * keep) as usize).max(least) * 3;
            let corners = VertexDataAdapter::new(&place, 12, 0).ok().filter(|_| n < p.len())?;
            let how = SimplifyOptions::Sparse | hems | loose;
            let few = simplify_with_attributes_and_locks(p, &corners, &paint, &tune, 32, &flags, n, 1.0, how, None);
            (!few.is_empty()).then_some(few)
        };
        pieces.iter().map(|p| one(p).unwrap_or_else(|| p.clone())).collect()
    }
}
