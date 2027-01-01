// SPDX-License-Identifier: Apache-2.0
//! Clothes cover what lies under them, in every move.

use super::{
    cloth::Cloth,
    drill::{DT, SLOPES, Script, asides, everybody, stances, step, turns},
};
use bevy::{math::Affine3A, prelude::*};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Mutex,
};

/// One part of a model by its name: skin, top, bottom, glove_l. A bottom with a skirt is three: skirt, shorts and belt.
#[derive(Default)]
struct Piece {
    name: String,
    at: Vec<Vec3>,
    joint: Vec<[usize; 4]>,
    weight: Vec<[f32; 4]>,
    faces: Vec<[usize; 3]>,
    /// Faces away from hems and edges.
    inner: Vec<bool>,
}

/// A place on what lies below, and the cloth that may ever be over it.
struct Spot {
    piece: usize,
    face: usize,
    part: Vec3,
    area: f32,
    over: Vec<(usize, usize)>,
}

struct Dressed {
    inverse: Vec<Affine3A>,
    ups: Vec<Option<usize>>,
    pieces: Vec<Piece>,
    spots: Vec<Spot>,
}

/// How far cloth slides over the body, how thick the air below it may be, and how near a hem does not count.
const REACH: f32 = 0.11;
const AIR: f32 = 0.05;
const RIM: f32 = 0.010;
/// What stands out by less cannot be seen.
const SEEN: f32 = 0.0004;

fn normal(t: [Vec3; 3]) -> Vec3 {
    (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero()
}

/// The nearest point of a triangle.
fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let (d3, d4) = (ab.dot(p - b), ac.dot(p - b));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let (d5, d6) = (ab.dot(p - c), ac.dot(p - c));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let all = va + vb + vc;
    if all.abs() < 1e-14 { a } else { a + ab * (vb / all) + ac * (vc / all) }
}

/// How far a line from `p` goes until it meets a triangle.
fn meets(p: Vec3, way: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e, f) = (b - a, c - a);
    let h = way.cross(f);
    let det = e.dot(h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = p - a;
    let u = s.dot(h) / det;
    let q = s.cross(e);
    let v = way.dot(q) / det;
    let t = f.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

impl Piece {
    fn face(&self, at: &[Vec3], f: usize) -> [Vec3; 3] {
        self.faces[f].map(|i| at[i])
    }

    /// Finds the edges: where a face has no neighbour, or where the cloth turns in on itself.
    fn edges(&mut self) {
        let key = |i: usize| (self.at[i] * 5000.0).round().as_ivec3();
        let mut sides: HashMap<_, Vec<usize>> = HashMap::new();
        for (n, f) in self.faces.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (key(f[k]), key(f[(k + 1) % 3]));
                sides.entry(if a.to_array() < b.to_array() { (a, b) } else { (b, a) }).or_default().push(n);
            }
        }
        let turned = |f: &[usize]| {
            let n = |f: usize| normal(self.face(&self.at, f));
            f.len() < 2 || f[1..].iter().any(|g| n(f[0]).dot(n(*g)) < -0.2)
        };
        let rim: Vec<[Vec3; 2]> = sides
            .iter()
            .filter(|(k, f)| k.0 != k.1 && turned(f))
            .map(|((a, b), _)| [a.as_vec3() / 5000.0, b.as_vec3() / 5000.0])
            .collect();
        let far = |p: Vec3| {
            rim.iter().all(|[a, b]| {
                let t = ((p - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
                p.distance_squared(*a + (*b - *a) * t) > RIM * RIM
            })
        };
        let inner = self.faces.iter().map(|f| far((self.at[f[0]] + self.at[f[1]] + self.at[f[2]]) / 3.0)).collect();
        self.inner = inner;
    }

    /// The skirt, what is worn below it and the belt, if there is a skirt: cloth that hangs on the bones of a hem.
    fn apart(self, hem: impl Fn(usize) -> bool) -> Vec<Self> {
        let mut same: HashMap<_, usize> = HashMap::new();
        let mut of: Vec<usize> = (0..self.at.len()).collect();
        fn root(of: &mut [usize], mut i: usize) -> usize {
            while of[i] != i {
                of[i] = of[of[i]];
                i = of[i];
            }
            i
        }
        for (i, p) in self.at.iter().enumerate() {
            let first = *same.entry((*p * 5000.0).round().as_ivec3()).or_insert(i);
            let (a, b) = (root(&mut of, i), root(&mut of, first));
            of[a] = b;
        }
        for f in &self.faces {
            for k in [1, 2] {
                let (a, b) = (root(&mut of, f[0]), root(&mut of, f[k]));
                of[a] = b;
            }
        }
        let mut parts: BTreeMap<usize, Vec<[usize; 3]>> = BTreeMap::new();
        for f in &self.faces {
            parts.entry(root(&mut of, f[0])).or_default().push(*f);
        }
        let hangs =
            |f: &[[usize; 3]]| f.iter().flatten().any(|i| (0..4).any(|k| self.weight[*i][k] > 0.5 && hem(self.joint[*i][k])));
        if !parts.values().any(|f| hangs(f)) {
            return vec![self];
        }
        let part = |faces: Vec<[usize; 3]>| {
            let y = |i: &usize| self.at[*i].y;
            let (low, high) = faces.iter().flatten().map(y).fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
            let name = if hangs(&faces) {
                "skirt"
            } else if high - low < 0.08 {
                "belt"
            } else {
                "shorts"
            };
            Self {
                name: name.into(),
                at: self.at.clone(),
                joint: self.joint.clone(),
                weight: self.weight.clone(),
                faces,
                ..default()
            }
        };
        parts.into_values().map(part).collect()
    }

    fn posed(&self, by: &[Affine3A]) -> Vec<Vec3> {
        let to = |i: usize| {
            let (j, w) = (self.joint[i], self.weight[i]);
            (0..4).filter(|k| w[*k] > 0.0).map(|k| by[j[k]].transform_point3(self.at[i]) * w[k]).sum::<Vec3>()
        };
        (0..self.at.len()).map(to).collect()
    }
}

/// What may lie under what.
fn under(below: &str, over: &str) -> bool {
    match below {
        "skin" => over == "top" || kind(over) == "bottom" || over.starts_with("glove"),
        "bottom" => over == "top",
        "shorts" => over == "skirt" || over == "belt",
        _ => false,
    }
}

/// Cloth of one kind covers together: a vest does not hide what a skirt covers.
fn kind(name: &str) -> &str {
    if ["skirt", "shorts", "belt"].contains(&name) { "bottom" } else { name }
}

impl Dressed {
    fn new(name: &str, part: &str) -> Option<Self> {
        let file = std::path::Path::new(&crate::bundle::folder()).join(format!("people/{name}.glb"));
        let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&std::fs::read(file).ok()?).ok()?;
        let blob = blob?;
        let raw = super::drill::raw(name)?;
        let ups: Vec<_> = raw.bones.iter().map(|b| b.1).collect();
        let place = |n: Option<&str>| raw.bones.iter().position(|b| Some(b.0.as_str()) == n).unwrap_or(0);
        let joints: Vec<_> = document.skins().next()?.joints().map(|j| place(j.name())).collect();
        let mut pieces = vec![];
        for m in document.meshes() {
            let name = m.name().unwrap_or_default().to_string();
            if !["skin", "top", "bottom"].contains(&name.as_str()) && !name.starts_with("glove") {
                continue;
            }
            for p in m.primitives() {
                let r = p.reader(|_| Some(&blob));
                let index: Vec<usize> = r.read_indices()?.into_u32().map(|i| i as usize).collect();
                let piece = Piece {
                    name: name.clone(),
                    at: r.read_positions()?.map(Vec3::from).collect(),
                    joint: r.read_joints(0)?.into_u16().map(|j| j.map(|j| joints[j as usize])).collect(),
                    weight: r.read_weights(0)?.into_f32().collect(),
                    faces: index.chunks_exact(3).map(|f| [f[0], f[1], f[2]]).collect(),
                    inner: vec![],
                };
                let hem = |j: usize| raw.bones[j].0.starts_with("hem_");
                for mut piece in if name == "bottom" { piece.apart(hem) } else { vec![piece] } {
                    piece.edges();
                    pieces.push(piece);
                }
            }
        }
        let inverse = raw.whole(raw.bones.iter().map(|b| b.2)).iter().map(Affine3A::inverse).collect();
        let mut all = Self { inverse, ups, pieces, spots: vec![] };
        all.find(part);
        Some(all)
    }

    /// The places that lie under cloth while the model stands as it was made.
    fn find(&mut self, part: &str) {
        let mut spots = vec![];
        for (i, low) in self.pieces.iter().enumerate() {
            let over: Vec<(usize, usize, [Vec3; 3], Vec3, Vec3)> = self
                .pieces
                .iter()
                .enumerate()
                .filter(|(_, o)| under(&low.name, &o.name) && kind(&o.name).starts_with(part))
                .flat_map(|(k, o)| {
                    (0..o.faces.len()).map(move |f| {
                        let t = o.face(&o.at, f);
                        (k, f, t, normal(t), (t[0] + t[1] + t[2]) / 3.0)
                    })
                })
                .collect();
            for f in 0..low.faces.len() {
                let t = low.face(&low.at, f);
                let (n, area) = (normal(t), (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0);
                for part in [[1.0, 1.0, 1.0], [4.0, 1.0, 1.0], [1.0, 4.0, 1.0], [1.0, 1.0, 4.0]] {
                    let part = Vec3::from(part) / part.iter().sum::<f32>();
                    let p = t[0] * part.x + t[1] * part.y + t[2] * part.z;
                    let near: Vec<_> =
                        over.iter().filter(|o| o.4.distance_squared(p) < REACH * REACH && o.3.dot(n) > 0.2).collect();
                    let first = near
                        .iter()
                        .filter(|o| self.pieces[o.0].inner[o.1])
                        .filter_map(|o| Some((meets(p - n * 0.002, n, o.2).filter(|t| *t < AIR)?, o.0)))
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    let Some((_, by)) = first else { continue };
                    let own = kind(&self.pieces[by].name);
                    let over = near.iter().filter(|x| kind(&self.pieces[x.0].name) == own && self.pieces[x.0].inner[x.1]);
                    spots.push(Spot { piece: i, face: f, part, area: area / 4.0, over: over.map(|x| (x.0, x.1)).collect() });
                }
            }
        }
        self.spots = spots;
    }

    /// What stands out of its cloth: which through which, square centimetres, millimetres at most, and where at rest.
    fn bare(&self, bones: &[Transform], glove: &str) -> BTreeMap<(usize, usize), (f32, f32, Vec3)> {
        let whole = bones.iter().zip(&self.ups).fold(vec![], |mut all: Vec<Affine3A>, (t, up)| {
            all.push(up.map_or(Affine3A::IDENTITY, |u| all[u]) * t.compute_affine());
            all
        });
        let by: Vec<Affine3A> = whole.iter().zip(&self.inverse).map(|(a, b)| *a * *b).collect();
        let at: Vec<Vec<Vec3>> = self.pieces.iter().map(|p| p.posed(&by)).collect();
        let faces: Vec<Vec<([Vec3; 3], Vec3, f32)>> = self
            .pieces
            .iter()
            .zip(&at)
            .map(|(p, at)| {
                (0..p.faces.len())
                    .map(|f| {
                        let t = p.face(at, f);
                        let mid = (t[0] + t[1] + t[2]) / 3.0;
                        (t, mid, t.iter().map(|c| c.distance(mid)).fold(0.0, f32::max))
                    })
                    .collect()
            })
            .collect();
        let mut out = BTreeMap::new();
        for s in &self.spots {
            let name = &self.pieces[s.over[0].0].name;
            if name.starts_with("glove") && name != glove {
                continue;
            }
            let t = faces[s.piece][s.face].0;
            let p = t[0] * s.part.x + t[1] * s.part.y + t[2] * s.part.z;
            let mut best = (f32::MAX, Vec3::ZERO, (0, 0));
            for (k, f) in &s.over {
                let (t, mid, wide) = faces[*k][*f];
                let far = best.0 + wide;
                if mid.distance_squared(p) < far * far || best.0 == f32::MAX {
                    let q = nearest(p, t);
                    if q.distance(p) < best.0 {
                        best = (q.distance(p), q, (*k, *f));
                    }
                }
            }
            let k = best.2.0;
            let high = (p - best.1).dot(normal(faces[k][best.2.1].0));
            // Cloth that swung away hides it all the same. And without cloth right behind it, it is below a hem.
            let cloth = |i: usize| i != s.piece && self.pieces[i].name != "skin" && !self.pieces[i].name.starts_with("glove");
            let on = |way: Vec3, far: f32, i: usize| faces[i].iter().any(|f| meets(p, way, f.0).is_some_and(|t| t < far));
            let hidden = || (0..faces.len()).any(|i| cloth(i) && on(normal(t), 0.25, i)) || !on(-normal(t), 0.04, k);
            if high > SEEN && high > best.0 * 0.7 && !hidden() {
                let e: &mut (f32, f32, Vec3) = out.entry((s.piece, k)).or_default();
                let low = &self.pieces[s.piece];
                let rest = low.face(&low.at, s.face);
                e.0 += s.area * 1e4;
                if high * 1000.0 > e.1 {
                    (e.1, e.2) = (high * 1000.0, (rest[0] + rest[1] + rest[2]) / 3.0);
                }
            }
        }
        out
    }
}

type Found = BTreeMap<String, (f32, u32, String)>;

/// Everybody in every outfit goes through swings, moods and waiting, with hems that swing.
/// `only`: models that begin so, `part`: what covers, `each`: every how many frames.
fn look(only: &str, part: &str, each: usize) -> Found {
    let all = Mutex::new(Found::new());
    everybody(|g, name, skel| {
        if !name.starts_with(only) {
            return;
        }
        let model = Dressed::new(name, part).expect("a model");
        let mut found = Found::new();
        let level = stances(g, skel);
        let slopes = SLOPES[1..5].iter().map(|s| Vec2::from(*s)).chain([Vec2::ZERO]);
        let slopes = slopes.flat_map(|s| level.iter().map(move |st| (*st, s)));
        let flat = level.len() * 4;
        for (i, (mut st, slope)) in slopes.enumerate() {
            st.ball.y = slope.dot(st.ball.xz());
            let (st, i) = (&st, if i >= flat { i - flat } else { i + 1 });
            let scripts: Vec<Script> = turns(st, DT).into_iter().chain(asides(st)).collect();
            // Moods with the first club, swings with all.
            let scripts = scripts.iter().filter(|s| i == 0 || s.iter().any(|f| f.0 == "back"));
            for (script, left) in scripts.flat_map(|s| [(s, false), (s, true)]) {
                let (mut now, mut hem, mut t) = (None, Cloth::default(), 0.0);
                for (n, frame) in script.iter().enumerate() {
                    t += DT;
                    let mut s = step(skel, st, &mut now, frame, DT, left);
                    let p = now.unwrap_or(frame.2);
                    let place = Transform::from_translation(p.root * skel.size)
                        .with_rotation(Quat::from_rotation_y(p.root_yaw.to_radians()));
                    let by = hem.hang(&s.hem, place, Vec3::new(1.5, 0.0, 1.5), t, DT);
                    if n % each > 0 {
                        continue;
                    }
                    skel.sway(&mut s, &by);
                    for ((low, over), (area, high, at)) in model.bare(&s.bones, if left { "glove_r" } else { "glove_l" }) {
                        let (low, over) = (&model.pieces[low].name, &model.pieces[over].name);
                        let f = found.entry(format!("{name} {}: {low} through {over}", frame.0)).or_default();
                        f.1 += 1;
                        if area > f.0 {
                            (f.0, f.2) = (
                                area,
                                format!("{high:.0} mm, {:?}, left {left}, ground {slope}, {:.2} s, at {at:.2}", st.club, frame.1),
                            );
                        }
                    }
                }
            }
        }
        let mut all = all.lock().expect("faults");
        all.extend(found);
    });
    all.into_inner().expect("faults")
}

/// Lists all of it, for work on a model: `ONLY=saige_v7 cargo test --release cover_in_full -- --ignored --nocapture`.
#[test]
#[ignore = "prints a list"]
fn cover_in_full() {
    let mut all: Vec<_> = look("", "", 3).into_iter().collect();
    all.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    for (what, (area, n, note)) in all.iter().filter(|a| a.1.0 > 0.15) {
        println!("COVER {what}: {area:.1} cm2, {n} pictures, {note}");
    }
}

/// Legs stay under a skirt, whatever its hem does: in every swing, mood and pause, for both hands.
#[test]
fn a_skirt_covers_the_legs() {
    let bad: Vec<_> = look("saige", "bottom", 7).into_iter().filter(|f| f.1.0 > 0.5).collect();
    let list: Vec<_> = bad.iter().map(|(what, (area, n, note))| format!("{what}: {area:.1} cm2, {n} pictures, {note}")).collect();
    assert!(list.is_empty(), "{}", list.join("\n"));
}
