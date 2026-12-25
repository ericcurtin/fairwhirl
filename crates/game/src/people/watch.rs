// SPDX-License-Identifier: Apache-2.0
//! `--watch` looks at every frame for what must never be seen: a club in
//! somebody, feet in or off the ground, words on top of each other.

use super::{Actor, Who};
use crate::{app::Book, play::Game, studio::filmed, world::Loaded};
use bevy::{
    gltf::GltfMaterialName,
    mesh::{
        Indices, VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    platform::collections::HashMap,
    prelude::*,
};
use fairwhirl_core::{Club, Ground};

pub struct WatchPlugin;

impl Plugin for WatchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Seen>().add_systems(Last, (clubs, feet, words, tell).chain());
    }
}

/// Something wrong, from its first frame to its last.
struct Fault {
    from: f32,
    to: f32,
    frames: u32,
    worst: f32,
    fresh: bool,
    note: String,
}

#[derive(Resource, Default)]
struct Seen(HashMap<String, Fault>);

impl Seen {
    fn add(&mut self, what: String, size: f32, note: impl FnOnce() -> String) {
        let now = filmed();
        let f =
            self.0.entry(what).or_insert_with(|| Fault { from: now, to: now, frames: 0, worst: 0.0, fresh: true, note: note() });
        (f.to, f.frames, f.worst, f.fresh) = (now, f.frames + 1, f.worst.max(size), true);
    }
}

/// Logs each fault once, when it is over.
fn tell(mut seen: ResMut<Seen>, mut exit: MessageReader<AppExit>, mut quiet: Local<HashMap<String, u8>>) {
    let end = exit.read().next().is_some();
    seen.0.retain(|what, f| {
        let q = quiet.entry(what.clone()).or_default();
        *q = if f.fresh { 0 } else { *q + 1 };
        f.fresh = false;
        // Short gaps belong to the same fault.
        let over = end || *q > 6;
        if over {
            quiet.remove(what);
        }
        // Panels slide in and people jump for joy.
        let short = if what.contains("floats") {
            60
        } else if what.contains("the edge") {
            24
        } else {
            1
        };
        if over && f.frames >= short {
            warn!("WATCH {:.2} to {:.2} s, {} frames: {what}, {:.0} cm, {}", f.from, f.to, f.frames, f.worst * 100.0, f.note);
        }
        !over
    });
}

/// A person's surface in this frame.
struct Skin {
    piece: String,
    at: Vec<Vec3>,
    bone: Vec<usize>,
    names: Vec<String>,
    faces: Vec<[u32; 3]>,
}

type Pieces<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Mesh3d, &'static SkinnedMesh, Option<&'static GltfMaterialName>, &'static InheritedVisibility),
>;

fn skin(
    root: Entity,
    kids: &Query<&Children>,
    pieces: &Pieces,
    meshes: &Assets<Mesh>,
    binds: &Assets<SkinnedMeshInverseBindposes>,
    bones: &Query<(&GlobalTransform, &Name)>,
    only: impl Fn(&str) -> bool,
) -> Vec<Skin> {
    let mut out = vec![];
    for (_, m, s, name, seen) in kids.iter_descendants(root).filter_map(|e| pieces.get(e).ok()) {
        let piece = name.map_or("?".into(), |n| n.0.to_string());
        if !seen.get() || !only(&piece) {
            continue;
        }
        let (Some(mesh), Some(bind)) = (meshes.get(&m.0), binds.get(&s.inverse_bindposes)) else { continue };
        let (Some(at), Some(VertexAttributeValues::Uint16x4(joints)), Some(VertexAttributeValues::Float32x4(weights))) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
        ) else {
            continue;
        };
        let list: Vec<_> = s.joints.iter().map(|e| bones.get(*e).ok()).collect();
        let world: Vec<Mat4> =
            list.iter().zip(bind.iter()).map(|(b, i)| b.map_or(Mat4::IDENTITY, |b| b.0.to_matrix()) * *i).collect();
        let place = |i: usize| {
            let p = Vec3::from(at[i]);
            (0..4).map(|k| world[joints[i][k] as usize].transform_point3(p) * weights[i][k]).sum::<Vec3>()
        };
        let most =
            |i: usize| (0..4).max_by(|a, b| weights[i][*a].total_cmp(&weights[i][*b])).map_or(0, |k| joints[i][k] as usize);
        let index: Vec<u32> = match mesh.indices() {
            Some(Indices::U16(v)) => v.iter().map(|x| *x as u32).collect(),
            Some(Indices::U32(v)) => v.clone(),
            None => (0..at.len() as u32).collect(),
        };
        out.push(Skin {
            piece,
            at: (0..at.len()).map(place).collect(),
            bone: (0..at.len()).map(most).collect(),
            names: list.iter().map(|b| b.map_or(String::new(), |b| b.1.to_string())).collect(),
            faces: index.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
        });
    }
    out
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

/// Lines through the middle of a thing, in its own frame.
fn lines(name: &str, club: Option<Club>, putter: &str) -> Vec<(Vec3, Vec3)> {
    if name == "flagstick" {
        return vec![(Vec3::ZERO, Vec3::Y * 2.1)];
    }
    if name == "bag" {
        let at = |x: f32, z: f32| (Vec3::new(x, 0.05, z), Vec3::new(x, 1.1, z));
        return vec![at(0.0, 0.0), at(0.13, 0.0), at(-0.13, 0.0), at(0.0, 0.11), at(0.0, -0.11)];
    }
    let m = super::moves::Make::of(club.unwrap_or(Club::Iron7), putter);
    let low = Vec3::NEG_Y * m.len;
    let toe = Vec3::new(m.face.x, -m.len, m.toe);
    let mut v = vec![(Vec3::ZERO, low), (low, toe)];
    if name.contains("driver") || name.contains("wood") {
        v.push((Vec3::new(-0.08, -m.len, m.toe * 0.5), Vec3::new(0.01, -m.len, m.toe * 0.5)));
    }
    v
}

fn is_hand(bone: &str) -> bool {
    ["hand", "index", "middle", "ring", "pinky", "thumb"].iter().any(|h| bone.starts_with(h))
}

fn clubs(
    actors: Query<(Entity, &Actor, &GlobalTransform, &InheritedVisibility)>,
    held: Query<(&GlobalTransform, &InheritedVisibility)>,
    (kids, pieces): (Query<&Children>, Pieces),
    (meshes, binds): (Res<Assets<Mesh>>, Res<Assets<SkinnedMeshInverseBindposes>>),
    bones: Query<(&GlobalTransform, &Name)>,
    (book, game): (Res<Book>, Option<Res<Game>>),
    mut seen: ResMut<Seen>,
) {
    let mut things = vec![];
    for (_, a, _, v) in &actors {
        if !v.get() {
            continue;
        }
        let putter = &book.golfer(&a.id).putter;
        let club = a.club.as_ref().map(|(n, e)| (n.as_str(), *e));
        for (name, e) in club.into_iter().chain(a.bag.map(|e| ("bag", e))) {
            let kind = match name {
                n if n.contains("driver") => Club::Driver,
                n if n.contains("wood") => Club::Wood3,
                n if n.contains("hybrid") => Club::Hybrid4,
                n if n.contains("putter") => Club::Putter,
                n if n.contains("wedge") => Club::Sand,
                _ => Club::Iron7,
            };
            if let Ok((t, v)) = held.get(e)
                && v.get()
            {
                let l: Vec<_> = lines(name, Some(kind), putter)
                    .into_iter()
                    .map(|(a, b)| (t.transform_point(a), t.transform_point(b)))
                    .collect();
                things.push((a.id.clone(), name.to_string(), l));
            }
        }
    }
    for (root, a, at, v) in &actors {
        let near: Vec<_> = things
            .iter()
            .filter(|t| t.2.iter().any(|(p, q)| at.translation().xz().distance((*p + *q).xz() * 0.5) < 1.8))
            .collect();
        if near.is_empty() || !v.get() || a.skel.is_none() {
            continue;
        }
        let skins = skin(root, &kids, &pieces, &meshes, &binds, &bones, |_| true);
        for (whose, name, l) in near {
            for s in &skins {
                for (p, q) in l {
                    let mut hits: HashMap<&str, (f32, f32)> = default();
                    let (lo, hi) = (p.min(*q), p.max(*q));
                    for f in &s.faces {
                        let t = f.map(|i| s.at[i as usize]);
                        if t[0].max(t[1]).max(t[2]).cmplt(lo).any() || t[0].min(t[1]).min(t[2]).cmpgt(hi).any() {
                            continue;
                        }
                        let bone = s.names[s.bone[f[0] as usize]].as_str();
                        if let Some(k) = cut(*p, *q, t).filter(|_| !is_hand(bone)) {
                            let h = hits.entry(bone).or_insert((k, k));
                            *h = (h.0.min(k), h.1.max(k));
                        }
                    }
                    for (bone, (from, to)) in hits {
                        let long = p.distance(*q);
                        seen.add(format!("{whose}'s {name} in {} {} ({bone})", a.id, s.piece), (to - from) * long, || {
                            let motion = game.as_ref().map(|g| format!("{:?} {:?}", g.stage, g.motion));
                            format!("{:.0} cm down the club, {}", from * long * 100.0, motion.unwrap_or("menu".into()))
                        });
                    }
                }
            }
        }
    }
}

fn feet(
    actors: Query<(Entity, &Actor, &GlobalTransform, &InheritedVisibility)>,
    (kids, pieces): (Query<&Children>, Pieces),
    (meshes, binds): (Res<Assets<Mesh>>, Res<Assets<SkinnedMeshInverseBindposes>>),
    bones: Query<(&GlobalTransform, &Name)>,
    (loaded, game): (Option<Res<Loaded>>, Option<Res<Game>>),
    mut seen: ResMut<Seen>,
) {
    let Some(l) = loaded else { return };
    for (root, a, at, v) in &actors {
        let high = at.translation().y - l.map.height(at.translation().x as f64, at.translation().z as f64) as f32;
        if !v.get() || a.skel.is_none() || matches!(a.who, Who::Fan { .. }) || high.abs() > 3.0 {
            continue;
        }
        let mut low = [f32::MAX; 2];
        for s in skin(root, &kids, &pieces, &meshes, &binds, &bones, |p| p == "shoes") {
            for (p, b) in s.at.iter().zip(&s.bone) {
                let side = s.names[*b].ends_with("_r") as usize;
                low[side] = low[side].min(p.y - l.map.height(p.x as f64, p.z as f64) as f32);
            }
        }
        let note = || format!("{:?}", game.as_ref().map(|g| (g.stage, g.motion)));
        for (gap, side) in low.into_iter().zip(["left", "right"]) {
            if gap < -0.035 {
                seen.add(format!("{side} foot of {} in the ground", a.id), -gap, note);
            }
        }
        let gap = low[0].min(low[1]);
        if (0.03..5.0).contains(&gap) {
            seen.add(format!("{} floats", a.id), gap, note);
        }
    }
}

fn words(
    all: Query<(&Text, &TextColor, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CalculatedClip>)>,
    target: Query<&Camera, With<crate::camera::Front>>,
    mut seen: ResMut<Seen>,
) {
    let Some(size) = target.single().ok().and_then(|c| c.physical_target_size()) else { return };
    let screen = Rect::from_corners(Vec2::ZERO, size.as_vec2());
    let list: Vec<_> = all
        .iter()
        .filter(|x| x.4.get() && x.1.0.alpha() > 0.3 && !x.0.0.trim().is_empty() && x.2.size.x > 1.0)
        .filter_map(|x| {
            let r = Rect::from_center_size(x.3.translation, x.2.size * x.3.to_scale_angle_translation().0);
            x.5.is_none_or(|c| c.contains_point(r.center())).then_some((x.0.0.as_str(), r))
        })
        .collect();
    for (i, (s, r)) in list.iter().enumerate() {
        let inside = r.intersect(screen);
        if inside.width() < r.width() - 2.0 || inside.height() < r.height() - 2.0 {
            seen.add(format!("words over the edge: {s:?}"), 0.0, || format!("{r:?}"));
        }
        for (s2, r2) in &list[i + 1..] {
            let both = r.intersect(*r2);
            let least = (r.width() * r.height()).min(r2.width() * r2.height());
            if !both.is_empty() && both.width() * both.height() > least * 0.12 {
                seen.add(format!("words on words: {s:?} and {s2:?}"), 0.0, || format!("{both:?}"));
            }
        }
    }
}
