// SPDX-License-Identifier: Apache-2.0
//! What a body can do, measured on the skinned model: no limb inside the body, no joint past its range, nothing faster than muscles.

use super::rig::{Skeleton, Solved};
use bevy::{math::Affine3A, prelude::*};

/// A model as it is in the file: bones, and skin with the four bones each point follows.
#[derive(Default)]
pub struct Raw {
    pub bones: Vec<(String, Option<usize>, Transform)>,
    pub at: Vec<Vec3>,
    pub joint: Vec<[usize; 4]>,
    pub weight: Vec<[f32; 4]>,
    pub faces: Vec<[usize; 3]>,
}

impl Raw {
    /// The bone a point follows most.
    pub fn most(&self, i: usize) -> usize {
        let w = &self.weight[i];
        self.joint[i][(0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap_or(0)]
    }

    pub fn whole(&self, now: impl Iterator<Item = Transform>) -> Vec<Affine3A> {
        now.zip(&self.bones).fold(vec![], |mut all: Vec<Affine3A>, (t, (_, up, _))| {
            all.push(up.map_or(Affine3A::IDENTITY, |u| all[u]) * t.compute_affine());
            all
        })
    }
}

/// Skin that goes with one bone.
struct Patch {
    bone: usize,
    kind: &'static str,
    at: Vec<Vec3>,
    joint: Vec<[usize; 4]>,
    weight: Vec<[f32; 4]>,
    faces: Vec<[usize; 3]>,
    mid: Vec3,
    wide: f32,
}

/// A straight part of an arm: two bones, how far along it counts, and lines beside the middle.
struct Limb {
    side: usize,
    name: &'static str,
    ends: (usize, usize),
    from: f32,
    /// How far past the second bone it goes.
    to: f32,
    beside: f32,
}

pub struct Body {
    inverse: Vec<Affine3A>,
    patches: Vec<Patch>,
    limbs: Vec<Limb>,
    rest: Vec<Quat>,
    id: Ids,
}

struct Ids {
    chest: usize,
    head: usize,
    upper: [usize; 2],
    lower: [usize; 2],
    hand: [usize; 2],
    /// Bones whose turn against the one before has a highest speed: name, limits in and out of a swing.
    turns: Vec<(usize, &'static str, f32, f32)>,
}

/// A limb inside the body.
#[derive(Clone, Debug)]
pub struct Inside {
    pub limb: &'static str,
    pub side: usize,
    pub into: &'static str,
    /// Metres of the limb, and whether its middle goes in.
    pub long: f32,
    pub middle: bool,
}

/// Degrees a joint is at, and how far past its range.
#[derive(Clone, Debug)]
pub struct Angle {
    pub joint: String,
    pub now: f32,
    pub over: f32,
}

fn kind(bone: &str) -> Option<&'static str> {
    Some(match bone {
        "pelvis" | "spine_01" => "hips",
        "spine_02" => "waist",
        "spine_03" | "clavicle_l" | "clavicle_r" => "chest",
        "neck_01" => "neck",
        "head" => "head",
        b if b.starts_with("thigh") => "thigh",
        b if b.starts_with("calf") => "calf",
        b if b.starts_with("hem") => "hem",
        b if b.starts_with("hair") => "hair",
        _ => return None,
    })
}

impl Body {
    pub fn new(raw: &Raw) -> Option<Self> {
        let id = |n: &str| raw.bones.iter().position(|b| b.0 == n);
        let two = |n: &str| Some([id(&format!("{n}_l"))?, id(&format!("{n}_r"))?]);
        let rest = raw.whole(raw.bones.iter().map(|b| b.2));
        let mut patches: Vec<Patch> = vec![];
        for (bone, (name, ..)) in raw.bones.iter().enumerate() {
            let Some(kind) = kind(name) else { continue };
            let faces: Vec<_> = raw.faces.iter().filter(|f| raw.most(f[0]) == bone).collect();
            if faces.is_empty() {
                continue;
            }
            let mut new = std::collections::HashMap::new();
            let mut p =
                Patch { bone, kind, at: vec![], joint: vec![], weight: vec![], faces: vec![], mid: Vec3::ZERO, wide: 0.0 };
            for f in faces {
                p.faces.push(f.map(|i| {
                    *new.entry(i).or_insert_with(|| {
                        p.at.push(raw.at[i]);
                        p.joint.push(raw.joint[i]);
                        p.weight.push(raw.weight[i]);
                        p.at.len() - 1
                    })
                }));
            }
            let (lo, hi) = p.at.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let mid = (lo + hi) * 0.5;
            // Skin at a joint moves a little further than its bone.
            p.wide = p.at.iter().map(|p| p.distance(mid)).fold(0.0, f32::max) * 1.15 + 0.02;
            p.mid = rest[bone].inverse().transform_point3(mid);
            patches.push(p);
        }
        let (upper, lower, hand) = (two("upperarm")?, two("lowerarm")?, two("hand")?);
        let mut limbs = vec![];
        for side in 0..2 {
            let s = ["_l", "_r"][side];
            // Half the thickness of a bare arm, from its points about the middle of the bone.
            let thick = |a: usize, b: usize, twist: &str| {
                let (p, q) = (Vec3::from(rest[a].translation), Vec3::from(rest[b].translation));
                let own = [Some(a), id(&format!("{twist}{s}"))];
                let mut r: Vec<f32> = (0..raw.at.len())
                    .filter(|i| own.contains(&Some(raw.most(*i))))
                    .map(|i| raw.at[i] - p)
                    .filter(|v| (0.4..0.9).contains(&(v.dot(q - p) / (q - p).length_squared())))
                    .map(|v| v.reject_from(q - p).length())
                    .collect();
                r.sort_by(f32::total_cmp);
                r.get(r.len() / 4).copied().unwrap_or(0.03)
            };
            let mut add = |name, a, b, from, to, beside: f32| {
                limbs.push(Limb { side, name, ends: (a, b), from, to, beside: beside.max(0.0) })
            };
            add("upper arm", upper[side], lower[side], 0.45, 1.0, thick(upper[side], lower[side], "upperarm_twist") - 0.020);
            add("forearm", lower[side], hand[side], 0.0, 1.0, thick(lower[side], hand[side], "lowerarm_twist") - 0.012);
            for f in ["index", "middle", "pinky", "ring", "thumb"] {
                let Some(j) = (1..4).map(|i| id(&format!("{f}_0{i}{s}"))).collect::<Option<Vec<_>>>() else { continue };
                add("hand", hand[side], j[0], 0.0, 1.0, 0.0);
                add("fingers", j[0], j[1], 0.0, 1.0, 0.0);
                add("fingers", j[1], j[2], 0.0, 1.6, 0.0);
            }
        }
        let mut turns = vec![];
        // Outside a swing: quick everyday moves. In a swing: the fastest players, with a margin.
        for (name, calm, swing) in [
            ("pelvis", 480.0, 650.0),
            ("spine_03", 420.0, 700.0),
            ("head", 520.0, 520.0),
            ("upperarm", 720.0, 1300.0),
            ("lowerarm", 800.0, 1300.0),
            ("hand", 800.0, 2200.0),
            ("thigh", 720.0, 900.0),
            ("calf", 900.0, 1100.0),
        ] {
            if let Some(b) = id(name) {
                turns.push((b, name, calm, swing));
            }
            turns.extend(two(name).into_iter().flatten().map(|b| (b, name, calm, swing)));
        }
        let ids = Ids { chest: id("spine_03")?, head: id("head")?, upper, lower, hand, turns };
        let inverse = rest.iter().map(|r| r.inverse()).collect();
        let rest = rest.iter().map(|r| r.to_scale_rotation_translation().1).collect();
        Some(Self { inverse, patches, limbs, rest, id: ids })
    }

    /// Hands and arms inside the body. A finger may lie in the hair.
    pub fn inside(&self, now: &[Affine3A]) -> Vec<Inside> {
        let lines: Vec<_> = self
            .limbs
            .iter()
            .map(|l| {
                let (a, b) = (Vec3::from(now[l.ends.0].translation), Vec3::from(now[l.ends.1].translation));
                (a.lerp(b, l.from), a.lerp(b, l.to))
            })
            .collect();
        let mut out: Vec<Inside> = vec![];
        for p in &self.patches {
            let mid = now[p.bone].transform_point3(p.mid);
            let near: Vec<usize> = (0..lines.len())
                .filter(|i| {
                    let (a, b) = lines[*i];
                    let t = ((mid - a).dot(b - a) / (b - a).length_squared().max(1e-8)).clamp(0.0, 1.0);
                    a.lerp(b, t).distance(mid) < p.wide + self.limbs[*i].beside
                })
                .filter(|i| !(p.kind == "hair" && ["hand", "fingers"].contains(&self.limbs[*i].name)))
                .collect();
            if near.is_empty() {
                continue;
            }
            let at = self.skin(p, now);
            let boxes: Vec<_> = p
                .faces
                .iter()
                .map(|f| {
                    let t = f.map(|i| at[i]);
                    (t, t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
                })
                .collect();
            for i in near {
                let (l, (a, b)) = (&self.limbs[i], lines[i]);
                let side = (b - a).any_orthonormal_vector() * l.beside;
                let other = (b - a).normalize_or(Vec3::Y).cross(side);
                let beside = if l.beside > 0.0 { &[Vec3::ZERO, side, -side, other, -other][..] } else { &[Vec3::ZERO] };
                for (n, off) in beside.iter().enumerate() {
                    let (a, b) = (a + *off, b + *off);
                    let (lo, hi) = (a.min(b), a.max(b));
                    let mut hits = boxes
                        .iter()
                        .filter(|(_, l, h)| !h.cmplt(lo).any() && !l.cmpgt(hi).any())
                        .filter_map(|(t, ..)| cut(a, b, *t))
                        .fold(None, |old: Option<(f32, f32)>, k| Some(old.map_or((k, k), |(x, y)| (x.min(k), y.max(k)))));
                    // Going in and not out again: all the rest of it is inside.
                    if let Some((x, y)) = hits.as_mut().filter(|(x, y)| (y - x) * a.distance(b) < 0.004) {
                        *y = 1.0;
                        *x = x.min(1.0);
                    }
                    let Some((x, y)) = hits else { continue };
                    let long = (y - x) * a.distance(b);
                    match out.iter_mut().find(|o| o.limb == l.name && o.side == l.side && o.into == p.kind) {
                        Some(o) => (o.long, o.middle) = (o.long.max(long), o.middle || n == 0),
                        None => out.push(Inside { limb: l.name, side: l.side, into: p.kind, long, middle: n == 0 }),
                    }
                }
            }
        }
        out
    }

    /// How much of the middle of each arm, from below the armpit to above the wrist, is inside the clothed trunk, metres.
    /// It goes in where the cloth faces it and out where it sees the back of it.
    pub fn buried(&self, now: &[Affine3A]) -> [f32; 2] {
        let at = |b: usize| Vec3::from(now[b].translation);
        let lines = [0, 1].map(|s| {
            let (shoulder, elbow, wrist) = (at(self.id.upper[s]), at(self.id.lower[s]), at(self.id.hand[s]));
            [(shoulder.lerp(elbow, 0.45), elbow), (elbow, elbow.lerp(wrist, 0.9))]
        });
        let mut hits: [Vec<(f32, f32)>; 2] = default();
        for p in self.patches.iter().filter(|p| ["chest", "waist", "hips"].contains(&p.kind)) {
            let mid = now[p.bone].transform_point3(p.mid);
            let near = |(a, b): (Vec3, Vec3)| {
                let t = ((mid - a).dot(b - a) / (b - a).length_squared().max(1e-8)).clamp(0.0, 1.0);
                a.lerp(b, t).distance(mid) < p.wide
            };
            if !lines.iter().flatten().any(|l| near(*l)) {
                continue;
            }
            let skin = self.skin(p, now);
            for t in p.faces.iter().map(|f| f.map(|i| skin[i])) {
                for (line, hits) in lines.iter().zip(&mut hits) {
                    let mut from = 0.0;
                    for (a, b) in line {
                        if let Some(k) = cut(*a, *b, t) {
                            let way = -(t[1] - t[0]).cross(t[2] - t[0]).dot(*b - *a).signum();
                            hits.push((from + k * a.distance(*b), way));
                        }
                        from += a.distance(*b);
                    }
                }
            }
        }
        hits.map(|mut h| {
            h.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut now, mut least) = (0.0f32, 0.0f32);
            for x in &h {
                now += x.1;
                least = least.min(now);
            }
            let (mut layers, mut from, mut all) = (-least, 0.0, 0.0);
            for (k, way) in h {
                all += if layers > 0.5 { k - from } else { 0.0 };
                (layers, from) = (layers + way, k);
            }
            all
        })
    }

    /// The points of a patch where the bones take them.
    fn skin(&self, p: &Patch, now: &[Affine3A]) -> Vec<Vec3> {
        let one = |i: usize| {
            let part = |k: usize| {
                let b = p.joint[i][k];
                now[b].transform_point3(self.inverse[b].transform_point3(p.at[i])) * p.weight[i][k]
            };
            (0..4).filter(|k| p.weight[i][*k] > 0.0).map(part).sum::<Vec3>()
        };
        (0..p.at.len()).map(one).collect()
    }

    /// Joints past what people can do. Ranges: American Academy of Orthopaedic Surgeons, "Joint Motion:
    /// Method of Measuring and Recording"; the shoulder blade adds to those of the shoulder.
    pub fn angles(&self, skel: &Skeleton, now: &[Affine3A]) -> Vec<Angle> {
        let turn = |i: usize| (Quat::from_mat3a(&now[i].matrix3) * self.rest[i].inverse()).normalize();
        let pos = |i: usize| Vec3::from(now[i].translation);
        let chest = turn(self.id.chest);
        let mut out = vec![];
        let angle = |joint: String, now: f32, low: f32, high: f32| Angle { joint, now, over: (now - high).max(low - now) };
        for s in 0..2 {
            let name = |n: &str| format!("{} {n}", ["left", "right"][s]);
            let k = if s == 0 { 1.0 } else { -1.0 };
            let (u, l, h) = (self.id.upper[s], self.id.lower[s], self.id.hand[s]);
            let (up, fore) = ((pos(l) - pos(u)).normalize_or(Vec3::NEG_Y), (pos(h) - pos(l)).normalize_or(Vec3::NEG_Y));
            let flex = up.angle_between(fore).to_degrees();
            out.push(angle(name("elbow"), flex, 0.0, 150.0));
            // The upper arm in the frame of the chest: behind it, and across it.
            let q = chest.inverse();
            let (cu, cf) = (q * up, q * fore);
            // Less far back the higher the arm is.
            let back = (-cu.z).clamp(-1.0, 1.0).asin().to_degrees();
            out.push(angle(name("shoulder back"), back, -90.0, 60.0 - 25.0 * (cu.y + 1.0).clamp(0.0, 2.0)));
            let across = (-cu.x * k).clamp(-1.0, 1.0).asin().to_degrees();
            // In front of the chest an arm goes further over than when it hangs.
            out.push(angle(name("shoulder across"), across, -90.0, 30.0 + 30.0 * cu.z.max(0.0)));
            if flex > 20.0 && cu.y < 0.85 {
                let zero = Quat::from_rotation_arc(Vec3::NEG_Y, cu) * Vec3::Z;
                let f = cf.reject_from(cu);
                let inward = zero.cross(f).dot(cu).atan2(zero.dot(f)).to_degrees() * k;
                out.push(angle(name("shoulder turn"), inward, -90.0, 90.0));
            }
            let Some(shape) = skel.shape(s) else { continue };
            let [f, a, n] = shape.axes.map(|x| turn(h) * x);
            if flex > 20.0 {
                let zero = (-up).reject_from(fore);
                let thumb = a.reject_from(fore);
                let inward = zero.cross(thumb).dot(fore).atan2(zero.dot(thumb)).to_degrees() * k;
                out.push(angle(name("forearm turn"), inward, -85.0, 85.0));
            }
            let all = fore.angle_between(f).to_degrees();
            let (bend, cock) = (fore.dot(n), -fore.dot(a));
            let part = all / bend.hypot(cock).max(1e-5);
            let (bend, cock) = (bend * part, cock * part);
            // Back 70, down 80, to the thumb 20, to the little finger 35, and never two at their ends.
            let far = (bend / if bend > 0.0 { 70.0 } else { 80.0 }).hypot(cock / if cock > 0.0 { 25.0 } else { 35.0 });
            let way = if (bend / 75.0).abs() > (cock / 30.0).abs() { "wrist bend" } else { "wrist sideways" };
            out.push(Angle { joint: name(way), now: all, over: all * (1.0 - 1.0 / far.max(1e-3)) });
        }
        let look = chest.inverse() * (turn(self.id.head) * Vec3::Z);
        out.push(Angle {
            joint: "neck".into(),
            now: look.x.atan2(look.z).to_degrees().abs(),
            over: look.x.atan2(look.z).to_degrees().abs() - 80.0,
        });
        out
    }

    /// Joints that turn faster than anybody: degrees a second and the limit.
    pub fn speeds(&self, old: &[Transform], new: &[Transform], dt: f32, swing: bool) -> Vec<(String, f32, f32)> {
        let list = self.id.turns.iter().map(|(b, name, calm, fast)| {
            let v = old[*b].rotation.angle_between(new[*b].rotation).to_degrees() / dt;
            (name.to_string(), v, if swing { *fast } else { *calm })
        });
        list.collect()
    }
}

/// How each part of an arm lies to the model of a skeleton.
pub fn solved(raw: &Raw, skel: &Skeleton, s: &mut Solved) -> Vec<Affine3A> {
    let still = vec![Vec3::ZERO; s.hem.len()];
    skel.sway(s, &still);
    raw.whole(s.bones.iter().copied())
}

/// Where a line from `a` to `b` goes through a triangle, 0 to 1.
fn cut(a: Vec3, b: Vec3, t: [Vec3; 3]) -> Option<f32> {
    let (d, e, f) = (b - a, t[1] - t[0], t[2] - t[0]);
    let p = d.cross(f);
    let det = e.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = a - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e);
    let v = d.dot(q) / det;
    let k = f.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&k)).then_some(k)
}
