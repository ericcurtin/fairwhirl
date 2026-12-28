// SPDX-License-Identifier: Apache-2.0
//! Buildings, boats and other set pieces.

use super::{
    detail::Shape,
    kit::{Kit, Parts, Piece},
    moving::{self, FlowMaterial, Flows, Motion},
    water::mirrored,
};
use crate::quality::{Quality, Tier};
use bevy::{
    camera::visibility::VisibilityRange,
    light::NotShadowCaster,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::render_resource::Face,
};
use fairwhirl_content::{HoleMap, course::file_name, terrain::is_town};
use std::collections::BTreeSet;

pub type Made = Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)>;

/// Metres from which a building with a plainer version shows that one.
fn plain(q: &Quality) -> f32 {
    if q.tier == Tier::Lowest { 40.0 } else { 140.0 }
}

#[derive(Resource)]
pub struct Yard {
    models: HashMap<String, Made>,
    sizes: HashMap<String, f32>,
    /// Moving parts by building and place in its list.
    moves: HashMap<(String, usize), Motion>,
    flows: Flows,
    /// Metres from which plainer versions are shown.
    plain: f32,
    /// Shapes without a shadow of their own.
    small: HashSet<AssetId<Mesh>>,
    /// Plainer shapes for far away: how far each is off in metres, the plainest last, and how wide the thing is.
    plainer: HashMap<String, (Vec<(f32, Made)>, f32)>,
}

/// At the end of the name of a club for a left-handed player: the same model mirrored.
pub const LEFT: &str = "_left";

/// A mirrored shape shows its other faces: the engine leaves out those in front and one looks into it.
fn inside_out(made: &Made, plain: &mut Assets<StandardMaterial>) -> Made {
    let turned = |mat: &Handle<StandardMaterial>, plain: &mut Assets<StandardMaterial>| {
        let mut m = plain.get(mat).cloned().unwrap_or_default();
        m.cull_mode = m.cull_mode.map(|f| if f == Face::Back { Face::Front } else { Face::Back });
        plain.add(m)
    };
    made.iter().map(|(mesh, mat, t)| (mesh.clone(), turned(mat, plain), *t)).collect()
}

/// The models that a site needs.
pub fn models(site: &str) -> Vec<String> {
    if is_town(site) {
        let houses: BTreeSet<_> = (0..12).map(|i| house(&format!("town_{i:02}")).to_string()).collect();
        houses.into_iter().chain(["town_wall".into(), "town_church".into()]).collect()
    } else {
        vec![model(site).to_string()]
    }
}

/// How many times its own size away a set piece of a property is still drawn. There one sees those of all
/// holes, and further away it is smaller than a letter.
fn reach() -> f32 {
    if crate::bundle::lean() { 70.0 } else { 260.0 }
}

/// Metres across.
fn size(made: &Made, meshes: &Assets<Mesh>) -> f32 {
    let of = |(mesh, _, t): &(Handle<Mesh>, Handle<StandardMaterial>, Transform)| {
        let all = meshes.get(mesh)?.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter();
        let all = all.map(|p| t.transform_point(Vec3::from(*p)));
        Some(all.fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p))))
    };
    let all = made.iter().filter_map(of).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    all.map_or(0.0, |(low, high)| low.distance(high))
}

/// Phones get by with the plainer half of the houses.
fn house(name: &str) -> &str {
    let few = ["00", "01", "02", "05", "04", "05", "04", "07", "01", "00", "10", "02"];
    let known = ["town_00", "town_01", "town_02", "town_04", "town_05", "town_07", "town_10"];
    let at = name.strip_prefix("town_").and_then(|n| n.parse::<usize>().ok()).and_then(|i| few.get(i));
    at.filter(|_| crate::bundle::lean()).and_then(|n| known.iter().find(|k| k.ends_with(n))).copied().unwrap_or(name)
}

/// The file of a site or a house.
fn model(site: &str) -> &str {
    house(file_name(site))
}

/// Phones hand over every shadow by itself. Marks, screws and labels of a bag or a bench lie in that of
/// the largest part, as far as their boxes tell. Houses are too large to judge by that.
fn small(made: &Made, meshes: &Assets<Mesh>) -> Vec<AssetId<Mesh>> {
    let of = |(mesh, _, t): &(Handle<Mesh>, Handle<StandardMaterial>, Transform)| {
        let at = meshes.get(mesh)?.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let all = at.iter().map(|p| t.transform_point(Vec3::from(*p)));
        let (low, high) = all.fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)));
        Some((mesh.id(), at.len(), low, high))
    };
    let parts: Vec<_> = made.iter().filter_map(of).collect();
    let Some(&(main, _, low, high)) = parts.iter().max_by_key(|p| p.1) else { return vec![] };
    if low.distance(high) > 3.0 {
        return vec![];
    }
    let inside = |l: Vec3, h: Vec3| l.cmpge(low - 0.02).all() && h.cmple(high + 0.02).all();
    parts.iter().filter(|p| p.0 != main && inside(p.2, p.3)).map(|p| p.0).collect()
}

/// Metres from the middle of a model to its furthest corner.
fn wide(made: &Made, meshes: &Assets<Mesh>) -> f32 {
    let of = |(mesh, _, t): &(Handle<Mesh>, Handle<StandardMaterial>, Transform)| {
        let at = meshes.get(mesh)?.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        Some(at.iter().map(|p| t.transform_point(Vec3::from(*p)).length()).fold(0.0, f32::max))
    };
    made.iter().filter_map(of).fold(0.0, f32::max)
}

impl Yard {
    pub fn new(flow: &mut Assets<FlowMaterial>, q: &Quality) -> Self {
        let (models, sizes, moves, small, plainer) = default();
        Self { models, sizes, moves, flows: Flows::new(flow), plain: self::plain(q), small, plainer }
    }

    /// Takes up a model, unless it is a plant or a person.
    pub fn learn(&mut self, name: &str, kit: &Kit, parts: &Parts, plain: &mut Assets<StandardMaterial>) {
        if name.starts_with("plants/") || name.starts_with("people/") {
            return;
        }
        let site = name.rsplit('/').next().unwrap_or(name);
        let mut off = std::collections::BTreeMap::<u32, Vec<Piece>>::new();
        let mut pieces = vec![];
        for p in parts.of(kit, name) {
            let far = p.path.trim_start_matches('/').split('/').next().and_then(|n| n.strip_prefix("off_")?.parse().ok());
            far.map_or(&mut pieces, |mm| off.entry(mm).or_default()).push(p);
        }
        for (i, p) in pieces.iter().enumerate() {
            if let Some(m) = p.path.rsplit('/').next().and_then(|part| Motion::of(site, part)) {
                self.moves.insert((site.to_string(), i), m);
            }
        }
        let made = parts.standard(pieces, plain);
        let thin = ["club_", "putter_", "flagstick"].iter().any(|n| site.starts_with(n));
        // The shadow of a club on the grass is always in view.
        if crate::bundle::lean() && !thin {
            self.small.extend(small(&made, &parts.meshes));
        }
        if !off.is_empty() {
            let far: Vec<_> = off.into_iter().map(|(mm, p)| (mm as f32 / 1000.0, parts.standard(p, plain))).collect();
            self.plainer.insert(site.to_string(), (far, wide(&made, &parts.meshes)));
        }
        if thin {
            self.models.insert(format!("{site}{LEFT}"), inside_out(&made, plain));
        }
        self.sizes.insert(site.to_string(), size(&made, &parts.meshes));
        self.models.insert(site.to_string(), made);
    }

    /// All shapes of a model, the finest first, with when each is shown if there are others.
    pub fn shapes(&self, name: &str) -> impl Iterator<Item = (Option<Shape>, &Made)> {
        let far = self.plainer.get(name);
        let off = move |k: usize| far.and_then(|f| f.0.get(k)).map_or(f32::MAX, |s| s.0);
        let more = far.map_or(&[][..], |f| &f.0).iter().enumerate().map(move |(k, (o, m))| ([*o, off(k + 1)], m));
        let first = self.models.get(name).map(|m| ([0.0, off(0)], m));
        first.into_iter().chain(more).map(move |(off, m)| (far.map(|f| Shape { off, wide: f.1 }), m))
    }

    pub fn parts(&self, name: &str) -> Option<&Made> {
        self.models.get(name)
    }

    pub fn put(&self, commands: &mut Commands, parent: Entity, name: &str, at: Transform) -> Option<Entity> {
        self.set(commands, parent, name, at, false, false, f32::MAX)
    }

    /// With `shows` the water mirrors it. What `floats` has no shadow: in clear water that would lie on the bottom,
    /// far below, as if the boat hung in the air.
    fn set(
        &self,
        commands: &mut Commands,
        parent: Entity,
        name: &str,
        at: Transform,
        shows: bool,
        floats: bool,
        end: f32,
    ) -> Option<Entity> {
        let made = self.models.get(name)?;
        let plain = format!("{name}_lod1");
        let far = self.models.get(&plain);
        let e = commands.spawn((at, Visibility::default(), Name::new(name.to_string()), ChildOf(parent))).id();
        let near = if far.is_some() { self.plain } else { end };
        let near = (near < f32::MAX).then(|| VisibilityRange::abrupt(0.0, near));
        let sets = [(name, Some(made), near), (&plain, far, Some(VisibilityRange::abrupt(self.plain, end.max(self.plain))))];
        for (own, made, range) in sets {
            let Some(made) = made else { continue };
            for (shape, shown) in self.shapes(own) {
                for (i, (mesh, mat, t)) in shown.iter().enumerate() {
                    let mut part = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *t, ChildOf(e)));
                    if shows {
                        part.insert(mirrored());
                    }
                    // A plainer shape in as many parts has the same ones in the same order.
                    let small = made.get(i).is_some_and(|m| made.len() == shown.len() && self.small.contains(&m.0.id()));
                    if floats || small {
                        part.insert(NotShadowCaster);
                    }
                    if let Some(r) = &range {
                        part.insert(r.clone());
                    }
                    if let Some(m) = self.moves.get(&(own.to_string(), i)) {
                        moving::stir(&mut part, *m, *t, &self.flows);
                    }
                    if let Some(s) = shape {
                        part.insert(s);
                    }
                }
            }
        }
        Some(e)
    }

    /// The next `most` set pieces after `from`, or all the ropes when there are no more. False after those.
    pub fn build(&self, commands: &mut Commands, root: Entity, map: &HoleMap, from: usize, most: usize) -> bool {
        // Phones leave out every third house.
        let lean = crate::bundle::lean();
        let homes = map.homes.iter().enumerate().filter(|(i, _)| !lean || i % 3 < 2).map(|h| h.1);
        let property = map.land.baked().is_some();
        let mut more = false;
        for (name, at, turn, scale) in map.sites.iter().filter(|s| !is_town(&s.0)).chain(homes).skip(from).take(most) {
            more = true;
            let place = Transform {
                translation: at.as_vec3(),
                // Models face +z, headings are measured from -z.
                rotation: Quat::from_rotation_y(std::f32::consts::PI - *turn as f32),
                scale: Vec3::splat(*scale as f32),
            };
            let moves = super::life::afloat(name, place, map);
            let floats = moves.as_ref().is_some_and(|a| a.floats());
            // A whole harbour full of boats is too much for a phone.
            let far = if lean && moves.is_some() { reach() * 0.55 } else { reach() };
            let end = self.sizes.get(model(name)).filter(|s| property && **s > 0.0).map_or(f32::MAX, |s| s * place.scale.x * far);
            let Some(e) = self.set(commands, root, model(name), place, true, floats, end) else {
                debug!("no model for {name}");
                continue;
            };
            if let Some(a) = moves {
                commands.entity(e).try_insert(a);
            }
        }
        if more {
            return true;
        }
        for rope in &map.ropes {
            for p in rope {
                self.put(commands, root, "rope_post", Transform::from_translation(p.as_vec3()));
            }
            for w in rope.windows(2) {
                let (a, b) = (w[0].as_vec3(), w[1].as_vec3());
                let d = b - a;
                let turn = Quat::from_rotation_arc(Vec3::X, d.normalize_or(Vec3::X));
                let at = Transform { translation: a + d * 0.5, rotation: turn, scale: Vec3::new(d.length() / 4.0, 1.0, 1.0) };
                self.put(commands, root, "rope_4m", at);
            }
        }
        false
    }
}
