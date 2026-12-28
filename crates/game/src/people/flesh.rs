// SPDX-License-Identifier: Apache-2.0
//! Spectators and their skin, posed as in the game: no arm may be inside the body.

use super::{
    act::{self, Manner},
    gallery,
    girth::{Girth, fill},
    moves::{self, Habit, Watch},
    rig::{Pose, Skeleton},
};
use bevy::prelude::*;
use std::collections::HashMap;

pub struct Model {
    pub skel: Skeleton,
    girth: Girth,
    parents: Vec<Option<usize>>,
    names: Vec<String>,
    /// Place at rest seen from each of up to four bones, and its share.
    skin: Vec<[(usize, Vec3, f32); 4]>,
    /// The bone a point follows most.
    bone: Vec<usize>,
    faces: Vec<[usize; 3]>,
}

pub fn load(name: &str) -> Option<Model> {
    let file = std::path::Path::new(&crate::bundle::folder()).join(format!("people/{name}.glb"));
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&std::fs::read(file).ok()?).ok()?;
    let blob = blob?;
    let (mut list, mut ids) = (vec![], HashMap::new());
    let mut todo = vec![(document.nodes().find(|n| n.name() == Some("pelvis"))?, None)];
    while let Some((n, parent)) = todo.pop() {
        let (t, r, _) = n.transform().decomposed();
        let me = list.len();
        ids.insert(n.index(), me);
        let at = Transform { translation: t.into(), rotation: Quat::from_array(r), ..default() };
        list.push((n.name().unwrap_or_default().to_string(), parent, at));
        todo.extend(n.children().map(|c| (c, Some(me))));
    }
    let of = document.skins().next()?;
    let joints: Vec<usize> = of.joints().map(|j| ids.get(&j.index()).copied()).collect::<Option<_>>()?;
    let binds: Vec<Mat4> =
        of.reader(|_| Some(&blob)).read_inverse_bind_matrices()?.map(|m| Mat4::from_cols_array_2d(&m)).collect();
    let (mut skin, mut bone, mut faces, mut worn) = (vec![], vec![], vec![], vec![]);
    for p in document.meshes().flat_map(|m| m.primitives()) {
        let r = p.reader(|_| Some(&blob));
        let (Some(at), Some(j), Some(w), Some(i)) = (r.read_positions(), r.read_joints(0), r.read_weights(0), r.read_indices())
        else {
            continue;
        };
        let first = skin.len();
        let index: Vec<usize> = i.into_u32().map(|i| i as usize + first).collect();
        faces.extend(index.chunks_exact(3).map(|c| [c[0], c[1], c[2]]));
        for ((at, j), w) in at.zip(j.into_u16()).zip(w.into_f32()) {
            let at = Vec3::from(at);
            skin.push([0, 1, 2, 3].map(|k| (joints[j[k] as usize], binds[j[k] as usize].transform_point3(at), w[k])));
            let most = (0..4).max_by(|a, b| w[*a].total_cmp(&w[*b]))?;
            bone.push(joints[j[most] as usize]);
            worn.push((at, joints[j[most] as usize]));
        }
    }
    let mut skel = Skeleton::new(&list)?;
    skel.wear(&fill(&worn, faces.iter().copied()));
    let girth = Girth::new(&skel, &worn, &list);
    let (names, parents) = list.into_iter().map(|(n, p, _)| (n, p)).unzip();
    Some(Model { skel, girth, parents, names, skin, bone, faces })
}

/// How much of the space round `p` a surface fills: 1 inside, 0 outside, also when it has holes.
fn wraps(p: Vec3, faces: &[[Vec3; 3]]) -> f32 {
    let one = |t: &[Vec3; 3]| {
        let [a, b, c] = t.map(|q| q - p);
        let (x, y, z) = (a.length(), b.length(), c.length());
        let down = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
        2.0 * a.dot(b.cross(c)).atan2(down)
    };
    faces.iter().map(one).sum::<f32>() / (4.0 * std::f32::consts::PI)
}

/// Metres from `p` to a triangle.
fn far(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let n = (b - a).cross(c - a);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(u, v)| n.cross(*v - *u).dot(p - *u) >= 0.0);
    if inside && n.length_squared() > 1e-14 {
        return (p - a).dot(n.normalize()).abs();
    }
    let edge = |u: Vec3, v: Vec3| {
        let d = v - u;
        p.distance(u + d * ((p - u).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0))
    };
    edge(a, b).min(edge(b, c)).min(edge(c, a))
}

/// The deepest point of an arm in the body or the head: metres, which part of the arm and of the body.
/// Every point of the skin in a pose.
pub fn posed(m: &Model, pose: &Pose) -> Vec<Vec3> {
    let s = m.skel.solve(pose, [0.0; 2], default());
    let mut now: Vec<Mat4> = vec![];
    for (i, t) in s.bones.iter().enumerate() {
        now.push(m.parents[i].map_or(Mat4::IDENTITY, |p| now[p]) * t.to_matrix());
    }
    m.skin.iter().map(|v| v.iter().map(|(b, p, w)| now[*b].transform_point3(*p) * *w).sum::<Vec3>()).collect()
}

fn deepest(m: &Model, pose: &Pose) -> (f32, String) {
    let at = posed(m, pose);
    let arm = |i: usize| {
        ["lowerarm", "hand", "index", "middle", "ring", "pinky", "thumb"].iter().any(|n| m.names[m.bone[i]].starts_with(n))
    };
    let upper = |i: usize| ["upperarm", "clavicle"].iter().any(|n| m.names[m.bone[i]].starts_with(n));
    let trunk: Vec<_> = m.faces.iter().filter(|f| f.iter().all(|i| !arm(*i) && !upper(*i))).collect();
    let body: Vec<_> = trunk.iter().map(|f| f.map(|i| at[i])).collect();
    let of: Vec<_> = trunk.iter().map(|f| f[0]).collect();
    let mine: Vec<usize> = (0..at.len()).filter(|i| !arm(*i) && !upper(*i)).collect();
    let (lo, hi) = mine.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), i| (l.min(at[*i]), h.max(at[*i])));
    let mut worst = (0.0, String::new());
    for i in (0..at.len()).filter(|i| arm(*i)).step_by(3) {
        let p = at[i];
        if p.cmplt(lo).any() || p.cmpgt(hi).any() {
            continue;
        }
        if wraps(p, &body) < 0.5 {
            continue;
        }
        let near = (0..body.len()).map(|f| (f, far(p, body[f]))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((f, deep)) = near.filter(|n| n.1 > worst.0) {
            worst = (deep, format!("{} in {}", m.names[m.bone[i]], m.names[m.bone[of[f]]]));
        }
    }
    worst
}

/// The models of all spectators.
fn everybody() -> Vec<String> {
    let all: Vec<_> =
        crate::world::kit::spectators().iter().map(|f| f["people/".len()..f.len() - ".glb".len()].to_string()).collect();
    assert!(all.len() > 10, "only {} spectators in the bundle", all.len());
    all
}

/// Metres a hand may press into cloth or hair.
const PRESS: f32 = 0.012;

#[test]
fn spectators_keep_their_arms_out_of_themselves() {
    let names = everybody();
    use Watch::*;
    let habits: Vec<Habit> = Habit::HANDS_FREE.into_iter().chain([Habit::Phone, Habit::Phones]).collect();
    let look = Vec3::new(0.1, -0.1, 1.0).normalize();
    let mut bad: std::collections::BTreeMap<String, (f32, String)> = default();
    let work = |name: &String| {
        let mut bad: Vec<(String, f32, String)> = vec![];
        let Some(m) = load(name) else {
            super::drill::missing(name);
            return bad;
        };
        let mut check = |what: String, pose: &Pose| {
            let (deep, how) = deepest(&m, pose);
            bad.push((what, deep, format!("{name}, {how}")));
        };
        for r in [0.02, 0.24, 0.47, 0.71, 0.98] {
            for habit in &habits {
                let rests = m.girth.step(&m.skel, None, &moves::bystander(Idle, 3.0 * r, r, *habit, &m.girth, look), 7.0, 0.1);
                check(format!("{habit:?}"), &rests);
                // Into clapping and back, as the pose follows in the game.
                for mood in [Track, Clap, Cheer, Gasp, Groan] {
                    let mut now = rests;
                    for n in 0..24 {
                        let want = if n < 12 { mood } else { Idle };
                        let want = moves::bystander(want, 3.0 * r + n as f32 / 15.0, r, *habit, &m.girth, look);
                        now = m.girth.step(&m.skel, Some(&now), &want, 7.0, 1.0 / 15.0);
                        if n % 3 == 1 {
                            check(format!("{habit:?} {mood:?} {}", if n < 12 { "to" } else { "from" }), &now);
                        }
                    }
                }
            }
            for (manner, foam) in [(Manner::Rowdy, true), (Manner::Rowdy, false), (Manner::Shocked, false)] {
                for mood in [Track, Clap, Cheer, Gasp, Groan] {
                    let mut p = moves::bystander(mood, r * 9.0, r, Habit::Loose, &m.girth, look);
                    act::join(&mut p, manner, mood, foam, &m.girth, r * 9.0);
                    let p = m.girth.step(&m.skel, None, &p, 7.0, 0.1);
                    check(format!("{manner:?} {foam} {mood:?}"), &p);
                }
            }
        }
        bad
    };
    std::thread::scope(|s| {
        let all: Vec<_> = names.iter().map(|n| s.spawn(move || work(n))).collect();
        for (what, deep, how) in all.into_iter().flat_map(|t| t.join().expect("the test itself failed")) {
            let b = bad.entry(what).or_default();
            if deep > b.0 {
                *b = (deep, how);
            }
        }
    });
    bad.retain(|_, b| b.0 > PRESS);
    let list: Vec<_> = bad.iter().map(|(k, (deep, how))| format!("{k}: {:.0} mm, {how}", deep * 1000.0)).collect();
    assert!(list.is_empty(), "{} places\n{}", list.len(), list.join("\n"));
}

/// How wide the thinnest place of a forearm is against the same place at rest: a twisted one is a stump.
fn wrist(m: &Model, at: &[Vec3], rest: &[Vec3], side: &str) -> f32 {
    let bone = |n: &str| m.names.iter().position(|b| *b == format!("{n}_{side}")).unwrap_or(0);
    let (fore, hand) = (bone("lowerarm"), bone("hand"));
    let near: Vec<usize> = (0..at.len())
        .filter(|i| {
            m.skin[*i].iter().any(|(b, p, w)| *b == hand && *w > 0.05 && p.length() < 0.045)
                && (m.bone[*i] == fore || m.bone[*i] == hand)
        })
        .collect();
    let wide = |all: &[Vec3]| {
        let mid = near.iter().map(|i| all[*i]).sum::<Vec3>() / near.len().max(1) as f32;
        near.iter().map(|i| all[*i].distance(mid)).sum::<f32>()
    };
    wide(at) / wide(rest)
}

/// Half of the phone.
const PHONE: Vec3 = Vec3::new(0.0357, 0.075, 0.0042);

#[test]
fn whoever_films_holds_the_phone() {
    let mut bad = vec![];
    for name in everybody() {
        let m = load(&name).expect("no such spectator");
        let rest = posed(&m, &moves::stand());
        for habit in [Habit::Phone, Habit::Phones] {
            for look in [Vec3::new(0.1, -0.1, 1.0), Vec3::new(-0.6, 0.1, 1.0)] {
                let want = moves::bystander(Watch::Idle, 1.0, 0.47, habit, &m.girth, look.normalize());
                let pose = m.girth.step(&m.skel, None, &want, 7.0, 0.1);
                let at = posed(&m, &pose);
                let s = m.skel.solve(&pose, [0.0; 2], default());
                let phone = gallery::phone(habit, [0, 1].map(|i| m.skel.held(&s, i)));
                let back = phone.to_matrix().inverse();
                for side in if habit == Habit::Phone { &["r"][..] } else { &["l", "r"] } {
                    let points = (0..at.len()).filter(|i| m.names[m.bone[*i]] == format!("hand_{side}"));
                    let points: Vec<Vec3> = points.map(|i| back.transform_point3(at[i]) - Vec3::Y * 0.076).collect();
                    let out = |p: &Vec3| (p.abs() - PHONE).max(Vec3::ZERO).length();
                    let deep = |p: &Vec3| (PHONE - p.abs()).min_element();
                    let near = points.iter().map(out).fold(f32::MAX, f32::min);
                    let inside = points.iter().map(deep).fold(0.0, f32::max);
                    let round = [1.0, -1.0].map(|k| points.iter().filter(|p| p.z * k > 0.0 && out(p) < 0.03).count());
                    let thin = wrist(&m, &at, &rest, side);
                    let what = format!("{name} {habit:?} {side}");
                    println!(
                        "{what}: {:.0} mm away, {:.0} mm in it, {round:?} points round it, wrist {thin:.2}",
                        near * 1000.0,
                        inside * 1000.0
                    );
                    if near > 0.012 || round.contains(&0) || thin < 0.8 {
                        bad.push(format!("{what}: {:.0} mm away, {round:?} points round it, wrist {thin:.2}", near * 1000.0));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} hands\n{}", bad.len(), bad.join("\n"));
}
