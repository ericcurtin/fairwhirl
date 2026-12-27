// SPDX-License-Identifier: Apache-2.0
//! `--watch` looks at every frame for what must never be seen: a club or an arm
//! in somebody, feet in or off the ground, words on top of each other.

use super::{Actor, Who};
use crate::{
    app::{Book, Round},
    camera::Eye,
    play::{Game, Motion},
    studio::filmed,
    world::Loaded,
};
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
        app.init_resource::<Seen>().add_systems(Last, (clubs, arms, joints, feet, words, tell).chain());
    }
}

/// Something wrong, from its first frame to its last.
struct Fault {
    from: f32,
    to: f32,
    frames: u32,
    worst: f32,
    /// When it was worst, and what went on then.
    at: f32,
    note: String,
    fresh: bool,
}

#[derive(Resource, Default)]
struct Seen(HashMap<String, Fault>);

impl Seen {
    fn add(&mut self, what: String, size: f32, note: impl FnOnce() -> String) {
        let now = filmed();
        let f = self.0.entry(what).or_insert_with(|| Fault {
            from: now,
            to: now,
            frames: 0,
            worst: -1.0,
            at: now,
            note: String::new(),
            fresh: true,
        });
        (f.to, f.frames, f.fresh) = (now, f.frames + 1, true);
        if size > f.worst {
            (f.worst, f.at, f.note) = (size, now, note());
        }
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
        } else if what.contains("slides") {
            4
        } else {
            1
        };
        if over && f.frames >= short {
            let (deep, unit) = (f.worst * 100.0, if what.starts_with("joint") { "degrees" } else { "cm" });
            warn!(
                "WATCH {:.2} to {:.2} s, {} frames: {what}, {deep:.1} {unit} at {:.2}, {}",
                f.from, f.to, f.frames, f.at, f.note
            );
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
    joints: Vec<Vec3>,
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
        let (Some(at), Some(VertexAttributeValues::Uint16x4(joints)), Some(weights)) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
        ) else {
            continue;
        };
        let Some(weights) = super::full(weights) else { continue };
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
            joints: list.iter().map(|b| b.map_or(Vec3::ZERO, |b| b.0.translation())).collect(),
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

/// What an arm must stay out of, by the bone that moves it.
fn part(bone: &str) -> Option<&'static str> {
    let is = |list: &[&str]| list.iter().any(|b| bone.starts_with(b));
    Some(match bone {
        _ if is(&["spine", "clavicle"]) => "torso",
        _ if is(&["pelvis"]) => "hips",
        _ if is(&["hem"]) => "skirt",
        _ if is(&["thigh"]) => "thigh",
        _ if is(&["calf"]) => "leg",
        _ if is(&["neck", "head", "eye"]) => "head",
        _ if is(&["hair"]) => "hair",
        // They close the holes at the shoulders.
        _ if is(&["upperarm"]) => ["left arm", "right arm"][bone.ends_with("_r") as usize],
        _ => return None,
    })
}

/// Points on the arms, below the middle of the upper arm: above it they grow out of the body.
fn limbs(skins: &[Skin]) -> Vec<(Vec3, &'static str)> {
    let mut out = vec![];
    for s in skins {
        let joint = |n: &str| s.names.iter().position(|x| x == n).map(|i| s.joints[i]);
        for (i, side) in ["_l", "_r"].into_iter().enumerate() {
            let (Some(a), Some(b)) = (joint(&format!("upperarm{side}")), joint(&format!("lowerarm{side}"))) else { continue };
            for (p, bone) in s.at.iter().zip(&s.bone) {
                let bone = s.names[*bone].as_str();
                if !bone.ends_with(side) {
                    continue;
                }
                let name = if is_hand(bone) {
                    ["left hand", "right hand"][i]
                } else if bone.starts_with("lowerarm") {
                    ["left forearm", "right forearm"][i]
                } else if bone.starts_with("upperarm") && (*p - a).dot(b - a) > 0.55 * (b - a).length_squared() {
                    ["left upper arm", "right upper arm"][i]
                } else {
                    continue;
                };
                out.push((*p, name));
            }
        }
    }
    // Every second one is close enough.
    out.into_iter().step_by(2).collect()
}

/// A closed surface that can say how deep a point is in it.
struct Solid(Vec<([Vec3; 3], &'static str)>);

impl Solid {
    fn new(skins: &[Skin], takes: impl Fn(&str) -> bool) -> Self {
        let mut faces = vec![];
        for s in skins {
            let names: Vec<_> = s.names.iter().map(|n| part(n).filter(|n| takes(n))).collect();
            let named = s.faces.iter().filter_map(|f| Some((f.map(|i| s.at[i as usize]), names[s.bone[f[0] as usize]]?)));
            // A face without a surface would be near to everything.
            faces.extend(named.filter(|(t, _)| (t[1] - t[0]).cross(t[2] - t[0]).length() > 1e-9));
        }
        Self(faces)
    }

    /// Which points are inside. Goes from each in six directions and counts the way out against
    /// the way in, so that clothes on skin and a hole in the model do no harm.
    fn holds(&self, points: &[Vec3]) -> Vec<bool> {
        const SQUARES: usize = 64;
        let (lo, hi) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let mut inside = vec![0; points.len()];
        for k in 0..3 {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            // Points by the square they lie in, seen along this axis.
            let size = Vec2::new(hi[u] - lo[u], hi[v] - lo[v]).max(Vec2::splat(1e-3)) * 1.001 / SQUARES as f32;
            let mut squares = vec![vec![]; SQUARES * SQUARES];
            for (i, p) in points.iter().enumerate() {
                let (x, y) = ((p[u] - lo[u]) / size.x, (p[v] - lo[v]) / size.y);
                squares[x as usize * SQUARES + y as usize].push(i);
            }
            let mut out = vec![[0, 0]; points.len()];
            for (t, _) in &self.0 {
                let (l, h) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                if l[u] > hi[u] || h[u] < lo[u] || l[v] > hi[v] || h[v] < lo[v] {
                    continue;
                }
                let cell = |x: f32, lo: f32, size: f32| (((x - lo) / size).max(0.0) as usize).min(SQUARES - 1);
                for x in cell(l[u], lo[u], size.x)..=cell(h[u], lo[u], size.x) {
                    for y in cell(l[v], lo[v], size.y)..=cell(h[v], lo[v], size.y) {
                        for i in &squares[x * SQUARES + y] {
                            let q = t.map(|q| q - points[*i]);
                            let edge = |a: Vec3, b: Vec3| a[u] * b[v] - a[v] * b[u];
                            let (a, b, c) = (edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1]));
                            let sum = a + b + c;
                            if sum == 0.0 || !((a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)) {
                                continue;
                            }
                            let ahead = (q[0][k] * a + q[1][k] * b + q[2][k] * c) / sum > 0.0;
                            let way = if (sum > 0.0) == ahead { 1 } else { -1 };
                            out[*i][ahead as usize] += way;
                        }
                    }
                }
            }
            inside.iter_mut().zip(out).for_each(|(n, o)| *n += (o[0] > 0) as u32 + (o[1] > 0) as u32);
        }
        inside.into_iter().map(|n| n >= 4).collect()
    }

    /// The way to the surface, and what is there. `own` is no body for this point: its own arm.
    fn depth(&self, p: Vec3, own: &str) -> (f32, &'static str) {
        let near = self.0.iter().filter(|(_, n)| *n != own).map(|(t, n)| (closest(p, *t).distance_squared(p), *n));
        let (d, n) = near.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, ""));
        (d.sqrt(), n)
    }
}

/// Those that are in the body without their own arm, too: the right one's, then the left one's.
fn out_of_sleeves<'a>(inside: Vec<&'a (Vec3, &'static str)>, without: &[Solid; 2]) -> Vec<&'a (Vec3, &'static str)> {
    let there: Vec<_> = inside.iter().map(|l| l.0).collect();
    let bare = without.each_ref().map(|s| s.holds(&there));
    let stays = |(i, l): (usize, &'a (Vec3, &'static str))| bare[l.1.starts_with("left") as usize][i].then_some(l);
    inside.into_iter().enumerate().filter_map(stays).collect()
}

/// The point of a triangle nearest to `p`.
fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let n = (b - a).cross(c - a);
    let q = p - n * (p - a).dot(n) / n.length_squared().max(1e-18);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(s, e)| (*e - *s).cross(q - *s).dot(n) >= 0.0);
    if inside {
        return q;
    }
    let edge = |s: Vec3, e: Vec3| s + (e - s) * ((p - s).dot(e - s) / (e - s).length_squared().max(1e-18)).clamp(0.0, 1.0);
    let all = [edge(a, b), edge(b, c), edge(c, a)];
    all.into_iter().min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p))).unwrap_or(a)
}

/// Flesh gives way and cloth lies loose: metres that are no fault.
fn gives(limb: &str, part: &str) -> f32 {
    match (limb, part) {
        (_, "hair") => 0.03,
        (l, _) if l.ends_with("hand") => 0.012,
        (l, _) if l.ends_with("forearm") => 0.015,
        _ => 0.03,
    }
}

fn arms(
    actors: Query<(Entity, &Actor, &GlobalTransform, &InheritedVisibility)>,
    eye: Query<&GlobalTransform, With<Eye>>,
    (kids, pieces): (Query<&Children>, Pieces),
    (meshes, binds): (Res<Assets<Mesh>>, Res<Assets<SkinnedMeshInverseBindposes>>),
    bones: Query<(&GlobalTransform, &Name)>,
    (game, round): (Option<Res<Game>>, Option<Res<Round>>),
    mut seen: ResMut<Seen>,
    (mut known, mut frame): (Local<HashMap<String, bool>>, Local<usize>),
) {
    let Ok(eye) = eye.single() else { return };
    *frame += 1;
    let mut all = vec![];
    for (i, (root, a, at, v)) in actors.iter().enumerate() {
        // There are many spectators and they move little: take turns.
        if matches!(a.who, Who::Fan { .. }) && (i + *frame) % 6 != 0 {
            continue;
        }
        let far = if matches!(a.who, Who::Fan { .. }) { 16.0 } else { 60.0 };
        if !v.get() || a.pose.is_none() || at.translation().distance(eye.translation()) > far {
            continue;
        }
        let skins = skin(root, &kids, &pieces, &meshes, &binds, &bones, |_| true);
        let body = Solid::new(&skins, |n| n != "hair");
        let hair = Solid::new(&skins, |n| n == "hair");
        // A forearm in its own wide sleeve is in no body.
        let without = ["right arm", "left arm"].map(|own| Solid::new(&skins, |n| n != "hair" && n != own));
        // A model with holes would never report anything: its own bones must be in it.
        let id = a.id.as_str();
        known.entry_ref(id).or_insert_with(|| {
            let joint = |n: &str| skins.iter().find_map(|s| Some(s.joints[s.names.iter().position(|x| x == n)?]));
            let inside = |n: &str| joint(n).is_some_and(|p| body.holds(&[p])[0]);
            let list = ["pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head"].map(|n| (n, inside(n)));
            let good = list.iter().all(|x| x.1);
            if good {
                info!("WATCH sees the arms of {id}")
            } else {
                warn!("WATCH cannot judge the arms of {id}: {list:?}")
            }
            good
        });
        let joint = |n: &str| skins.iter().find_map(|s| Some(s.joints[s.names.iter().position(|x| x == n)?])).unwrap_or_default();
        let uppers = [["upperarm_r", "lowerarm_r"].map(joint), ["upperarm_l", "lowerarm_l"].map(joint)];
        all.push((a, at.translation(), limbs(&skins), body, hair, uppers, without));
    }
    for (a, at, limbs, body, hair, uppers, without) in &all {
        let points: Vec<_> = limbs.iter().map(|l| l.0).collect();
        let others = all.iter().filter(|o| o.1 != *at && o.1.distance(*at) < 1.6).map(|o| (Some(o.0.id.as_str()), &o.3));
        for (whose, solid) in [(None, body), (None, hair)].into_iter().chain(others) {
            let mut inside: Vec<_> = limbs.iter().zip(solid.holds(&points)).filter(|x| x.1).map(|x| x.0).collect();
            if whose.is_none() && !inside.is_empty() {
                inside = out_of_sleeves(inside, without);
            }
            let mut worst: HashMap<(&str, &str), Vec<f32>> = default();
            for (p, limb) in inside.iter().step_by(1 + inside.len() / 80) {
                let left = limb.starts_with("left");
                let own = if whose.is_some() { "" } else { ["right arm", "left arm"][left as usize] };
                // An upper arm lies on its own surface, and a bent forearm against it.
                let [from, to] = uppers[left as usize];
                let near = from + (to - from) * ((*p - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
                if whose.is_none() && p.distance(near) < 0.065 {
                    continue;
                }
                let (d, part) = solid.depth(*p, own);
                worst.entry((*limb, part)).or_default().push(d);
            }
            for ((limb, part), mut deep) in worst {
                deep.sort_by(|a, b| b.total_cmp(a));
                // One or two stray points of a model are no arm.
                let (n, d) = (deep.len(), deep.get(3).copied().unwrap_or(0.0));
                if d > gives(limb, part) {
                    let whose = whose.map_or("own".into(), |w| format!("{w}'s"));
                    seen.add(format!("{limb} of {} in {whose} {part}", a.id), d, || {
                        format!("{n} points, {}", doing(a, game.as_deref(), round.as_deref()))
                    });
                }
            }
        }
    }
}

/// What somebody does just now, in the words of the program.
fn doing(a: &Actor, game: Option<&Game>, round: Option<&Round>) -> String {
    match (&a.who, game, round) {
        (Who::Golfer(_), Some(g), Some(r)) => {
            let felt = if let Motion::Feel(_, s) = g.motion { super::act::felt(g, r, s) } else { 0.0 };
            format!("{:?} {:?} {:?} felt {felt:.2} way {}", g.stage, g.club, g.motion, g.way)
        }
        (Who::Model, ..) => format!("menu, {:.2} s after coming", a.since.unwrap_or(0.0)),
        (w, g, _) => format!("{w:?} {:?}", g.map(|g| (g.stage, g.motion))),
    }
}

/// Where the arms, the head and the feet were a frame ago.
#[derive(Default)]
struct Past {
    /// Directions in the frame of the chest, and how far each turned last time.
    ways: HashMap<&'static str, (Vec3, f32)>,
    feet: [Vec3; 2],
}

/// Angles that no joint takes, jumps from one frame to the next, feet that slide.
fn joints(
    actors: Query<(Entity, &Actor, &GlobalTransform, &InheritedVisibility)>,
    eye: Query<&GlobalTransform, With<Eye>>,
    bones: Query<(&GlobalTransform, &Name)>,
    (loaded, game, round): (Option<Res<Loaded>>, Option<Res<Game>>, Option<Res<Round>>),
    time: Res<Time>,
    mut seen: ResMut<Seen>,
    (mut past, mut view): (Local<HashMap<Entity, Past>>, Local<Vec3>),
) {
    let Ok(eye) = eye.single() else { return };
    let cut = eye.translation().distance(std::mem::replace(&mut *view, eye.translation())) > 1.0;
    let dt = time.delta_secs().max(1e-3);
    past.retain(|e, _| actors.contains(*e));
    for (root, a, at, v) in &actors {
        let far = if matches!(a.who, Who::Fan { .. }) { 14.0 } else { 50.0 };
        if !v.get() || a.pose.is_none() || at.translation().distance(eye.translation()) > far {
            past.remove(&root);
            continue;
        }
        let all: HashMap<&str, Vec3> =
            a.bones.iter().filter_map(|e| bones.get(*e).ok()).map(|(t, n)| (n.as_str(), t.translation())).collect();
        let get = |n: &str| all.get(n).copied();
        let (Some(l), Some(r), Some(neck), Some(low)) = (get("upperarm_l"), get("upperarm_r"), get("neck_01"), get("spine_01"))
        else {
            continue;
        };
        let up = (neck - low).normalize_or(Vec3::Y);
        let right = (r - l).reject_from(up).normalize_or(Vec3::X);
        let front = up.cross(right);
        let chest = Mat3::from_cols(right, up, front);
        let mut bad = |what: String, deg: f32, more: &str| {
            seen.add(format!("joint, {what} of {}", a.id), deg / 100.0, || {
                format!("{more}{}", doing(a, game.as_deref(), round.as_deref()))
            })
        };
        let mut ways = vec![];
        for (side, name, own) in [("l", "left", [r, l]), ("r", "right", [l, r])] {
            let of = |n: &str| get(&format!("{n}_{side}"));
            let (Some(elbow), Some(hand), Some(index), Some(pinky), Some(middle)) =
                (of("lowerarm"), of("hand"), of("index_01"), of("pinky_01"), of("middle_01"))
            else {
                continue;
            };
            let (upper, fore) = ((elbow - own[1]).normalize_or_zero(), (hand - elbow).normalize_or_zero());
            let fingers = (middle - hand).normalize_or_zero();
            let thumb = (index - pinky).reject_from(fingers).normalize_or_zero();
            let palm = fingers.cross(thumb);
            let bend = upper.angle_between(fore).to_degrees();
            if bend > 150.0 {
                bad(format!("{name} elbow bent too far"), bend, "");
            }
            let wrist = fore.dot(palm).atan2(fore.dot(fingers)).to_degrees().abs();
            if wrist > 75.0 {
                bad(format!("{name} wrist bent too far"), wrist, "");
            }
            let aside = fore.dot(thumb).clamp(-1.0, 1.0).asin().to_degrees().abs();
            if aside > 45.0 {
                bad(format!("{name} wrist bent sideways"), aside, "");
            }
            // With a bent elbow the thumb goes from one side over the top to the other, never below.
            let top = (-upper).reject_from(fore).normalize_or_zero();
            let turned = thumb.reject_from(fore).normalize_or_zero().angle_between(top).to_degrees();
            if bend > 25.0 && turned > 118.0 {
                bad(format!("{name} forearm twisted"), turned, "");
            }
            let back = -upper.dot(front);
            if back > 0.9 {
                bad(format!("{name} arm too far back"), back.clamp(-1.0, 1.0).asin().to_degrees(), "");
            }
            let over = upper.dot((own[0] - own[1]).normalize_or_zero());
            if over > 0.8 {
                bad(format!("{name} arm too far across"), over.clamp(-1.0, 1.0).asin().to_degrees(), "");
            }
            let names = if side == "l" {
                ["left upper arm", "left forearm", "left hand"]
            } else {
                ["right upper arm", "right forearm", "right hand"]
            };
            ways.extend(names.into_iter().zip([upper, fore, fingers]));
        }
        if let (Some(l), Some(r)) = (get("eye_l"), get("eye_r")) {
            let across = (r - l).normalize_or(right);
            let turn = across.reject_from(up).normalize_or(right).angle_between(right).to_degrees();
            if turn > 78.0 {
                bad("head turned too far".into(), turn, "");
            }
            ways.push(("head", across));
        }
        let new = !past.contains_key(&root);
        let p = past.entry(root).or_default();
        let swings =
            game.as_ref().is_some_and(|g| matches!(g.motion, Motion::Down(..) | Motion::Flick(..) | Motion::Through(..)));
        for (name, way) in ways {
            let way = chest.transpose() * way;
            let (was, before) = p.ways.get(name).copied().unwrap_or((way, 0.0));
            let step = if cut { 0.0 } else { was.angle_between(way).to_degrees() };
            // Over quickly, and out of nothing.
            if !swings && step > 600.0 * dt && step > before * 3.0 + 5.0 {
                bad(format!("{name} jumps"), step, &format!("{:.0} degrees a second, ", step / dt));
            } else if !swings && step > 1300.0 * dt {
                bad(format!("{name} too quick"), step, &format!("{:.0} degrees a second, ", step / dt));
            }
            p.ways.insert(name, (way, step));
        }
        let Some(l) = &loaded else { continue };
        for (i, n) in ["ball_l", "ball_r"].into_iter().enumerate() {
            let Some(at) = get(n) else { continue };
            let was = std::mem::replace(&mut p.feet[i], at);
            let high = at.y - l.map.height(at.x as f64, at.z as f64) as f32;
            let fast = at.xz().distance(was.xz()) / dt;
            if !new
                && !cut
                && matches!(a.who, Who::Golfer(_) | Who::Caddie | Who::Model)
                && high < 0.05
                && (0.2..6.0).contains(&fast)
            {
                let what = format!("{} foot of {} slides", ["left", "right"][i], a.id);
                seen.add(what, at.xz().distance(was.xz()), || {
                    format!("{fast:.1} m/s, {}", doing(a, game.as_deref(), round.as_deref()))
                });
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from -1 to 1, turned outwards.
    fn block() -> Solid {
        let m = Cuboid::new(2.0, 2.0, 2.0).mesh().build();
        let at: Vec<Vec3> =
            m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect();
        let index: Vec<u32> = m.indices().unwrap().iter().map(|i| i as u32).collect();
        let faces = index.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        let bone = vec![0; at.len()];
        Solid::new(
            &[Skin { piece: "top".into(), at, bone, names: vec!["spine_01".into()], joints: vec![Vec3::ZERO], faces }],
            |_| true,
        )
    }

    #[test]
    fn a_forearm_in_its_own_sleeve_is_in_no_body() {
        // The sleeve is a box of its own beside the body, and reaches into it.
        let mut both = block();
        both.0.extend(block().0.iter().map(|(t, _)| (t.map(|p| p + Vec3::X * 1.5), "right arm")));
        let points = [(Vec3::new(1.8, 0.1, 0.0), "right forearm"), (Vec3::new(0.8, 0.1, 0.0), "right forearm")];
        assert_eq!(both.holds(&points.map(|p| p.0)), [true, true]);
        let left = out_of_sleeves(points.iter().collect(), &[block(), block()]);
        assert_eq!(left, [&points[1]]);
    }

    #[test]
    fn a_hand_in_the_body_is_seen_and_one_on_it_is_not() {
        let b = block();
        assert_eq!(b.holds(&[Vec3::new(0.3, 0.2, -0.95), Vec3::splat(0.99)]), [true, true]);
        assert!((b.depth(Vec3::new(0.3, 0.2, -0.95), "").0 - 0.05).abs() < 1e-4);
        let out = [Vec3::new(0.3, 0.2, -1.01), Vec3::new(1.2, 0.0, 0.0), Vec3::new(0.0, -1.1, 0.5)];
        assert_eq!(b.holds(&out), [false; 3]);
    }
}
