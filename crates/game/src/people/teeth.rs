// SPDX-License-Identifier: Apache-2.0
//! Expressions add up in the game: whatever comes on top of an open jaw, the teeth stay behind the chin.

use super::moves::{ANGRY, JAW, LAUGH, SAD, SMILE, SMIRK, SURPRISE};
use bevy::math::Vec3;

struct Part {
    at: Vec<Vec3>,
    /// How far each point goes with each expression.
    moves: Vec<Vec<Vec3>>,
    faces: Vec<[usize; 3]>,
}

impl Part {
    fn with(&self, face: &[(usize, f32)]) -> Vec<Vec3> {
        let to = |i: usize| self.at[i] + face.iter().map(|(m, w)| self.moves[*m][i] * *w).sum::<Vec3>();
        (0..self.at.len()).map(to).collect()
    }
}

/// Skin and mouth of a model whose face can move.
fn load(file: &std::path::Path) -> Option<[Part; 2]> {
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&std::fs::read(file).ok()?).ok()?;
    let blob = blob?;
    let part = |name: &str| {
        let p = document.meshes().find(|m| m.name() == Some(name))?.primitives().next()?;
        let r = p.reader(|_| Some(&blob));
        let at: Vec<Vec3> = r.read_positions()?.map(Vec3::from).collect();
        let moves: Vec<Vec<Vec3>> = r.read_morph_targets().filter_map(|t| Some(t.0?.map(Vec3::from).collect())).collect();
        let index: Vec<usize> = r.read_indices()?.into_u32().map(|i| i as usize).collect();
        let faces = index.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        (moves.len() > JAW).then_some(Part { at, moves, faces })
    };
    Some([part("skin")?, part("mouth")?])
}

/// Where a line from `p` straight to the front or the back meets a triangle: how far in front of `p`, and whether its
/// outside looks to the front.
fn meets(p: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, bool)> {
    let side = |u: Vec3, v: Vec3| (v.x - u.x) * (p.y - u.y) - (v.y - u.y) * (p.x - u.x);
    let (u, v, w) = (side(b, c), side(c, a), side(a, b));
    let all = u + v + w;
    let inside = (u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0);
    (inside && all.abs() > 1e-12).then(|| ((a.z * u + b.z * v + c.z * w) / all - p.z, all > 0.0))
}

/// How far a tooth may stand out before it can be seen, and how far behind it the skin may be.
const SEEN: f32 = 0.0005;
const DEEP: f32 = 0.04;

/// Triangles of the skin near the mouth, and which of them are the outside of the face: what the front sees at rest. The
/// lining of the mouth is not.
fn around<'a>(skin: &'a Part, mouth: &Part) -> (Vec<&'a [usize; 3]>, Vec<bool>) {
    let (lo, hi) = mouth.at.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let near = |f: &&[usize; 3]| f.iter().any(|i| skin.at[*i].cmpgt(lo - 0.08).all() && skin.at[*i].cmplt(hi + 0.08).all());
    let faces: Vec<&[usize; 3]> = skin.faces.iter().filter(near).collect();
    let rest: Vec<[Vec3; 3]> = faces.iter().map(|f| f.map(|i| skin.at[i])).collect();
    let outer = rest
        .iter()
        .map(|t| {
            let mid = (t[0] + t[1] + t[2]) / 3.0;
            !rest.iter().any(|o| meets(mid, *o).is_some_and(|(z, _)| z > SEEN))
        })
        .collect();
    (faces, outer)
}

/// Points of the mouth in front of the face, and the furthest in metres.
fn outside(skin: &Part, mouth: &Part, (faces, outer): &(Vec<&[usize; 3]>, Vec<bool>), face: &[(usize, f32)]) -> (usize, f32) {
    let (skin, mouth) = (skin.with(face), mouth.with(face));
    let now: Vec<[Vec3; 3]> = faces.iter().map(|f| f.map(|i| skin[i])).collect();
    let mut all = (0, 0.0f32);
    for p in mouth {
        let hits: Vec<(f32, bool)> =
            now.iter().zip(outer).filter_map(|(t, o)| meets(p, *t).map(|(z, front)| (z, front && *o))).collect();
        if hits.iter().any(|h| h.0 > 0.0) {
            continue;
        }
        let first = hits.iter().max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((z, true)) = first.filter(|h| h.0 < -SEEN && h.0 > -DEEP) {
            all = (all.0 + 1, all.1.max(-z));
        }
    }
    all
}

#[test]
fn teeth_stay_behind_the_chin() {
    // Everybody the game shows, whatever else lies in the folder.
    let mut names: Vec<String> = vec![];
    for g in fairwhirl_content::golfers::golfers() {
        names.extend(g.outfits.iter().map(|o| o.model.clone()).chain(g.friends.iter().map(|f| f.model.clone())));
        names.extend([g.worn(0).to_string(), g.caddie]);
    }
    names.sort();
    names.dedup();
    let folder = crate::bundle::folder();
    let files: Vec<_> = names.iter().map(|n| std::path::Path::new(&folder).join(format!("people/{n}.glb"))).collect();
    if let Some(gone) = files.iter().position(|f| !f.exists()) {
        return super::drill::missing(&names[gone]);
    }
    let on_top = [("laugh", LAUGH), ("smile", SMILE), ("surprise", SURPRISE), ("angry", ANGRY), ("sad", SAD), ("smirk", SMIRK)];
    let work = |file: &std::path::PathBuf| {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let Some([skin, mouth]) = load(file) else { return (name, None) };
        let near = around(&skin, &mouth);
        let mut bad = vec![];
        for (what, m) in on_top {
            for jaw in [0.0, 0.5, 1.0] {
                let (n, far) = outside(&skin, &mouth, &near, &[(m, 1.0), (JAW, jaw)]);
                if n > 0 {
                    bad.push(format!("{name}: {what} with the jaw at {jaw}, {n} points, {:.1} mm", far * 1000.0));
                }
            }
        }
        (name, Some(bad))
    };
    let done: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = files.iter().map(|f| s.spawn(move || work(f))).collect();
        all.into_iter().map(|t| t.join().expect("the test itself failed")).collect()
    });
    // Spectators have one face for good. Everybody else must have been looked at.
    let blind: Vec<_> =
        done.iter().filter(|(n, b)| b.is_none() && !n.starts_with("fan_") && !n.starts_with("guest_")).collect();
    assert!(blind.is_empty(), "no moving face found: {blind:?}");
    let list: Vec<_> = done.into_iter().filter_map(|d| d.1).flatten().collect();
    assert!(list.is_empty(), "{} places\n{}", list.len(), list.join("\n"));
}
