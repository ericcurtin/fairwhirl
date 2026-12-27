// SPDX-License-Identifier: Apache-2.0
//! Buildings, boats and other set pieces.

use super::{
    kit::{Kit, Parts},
    moving::{self, FlowMaterial, Flows, Motion},
    water::mirrored,
};
use crate::quality::{Quality, Tier};
use bevy::{
    camera::visibility::VisibilityRange, light::NotShadowCaster, platform::collections::HashMap, prelude::*,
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
    /// Moving parts by building and place in its list.
    moves: HashMap<(String, usize), Motion>,
    flows: Flows,
    /// Metres from which plainer versions are shown.
    plain: f32,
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

impl Yard {
    pub fn new(
        kit: &Kit,
        parts: &Parts,
        plain: &mut Assets<StandardMaterial>,
        flow: &mut Assets<FlowMaterial>,
        q: &Quality,
    ) -> Self {
        let (mut models, mut moves) = (HashMap::default(), HashMap::default());
        for name in kit.models.keys().filter(|n| !n.starts_with("plants/") && !n.starts_with("people/")) {
            let site = name.rsplit('/').next().unwrap_or(name);
            for (i, p) in parts.of(kit, name).iter().enumerate() {
                if let Some(m) = p.path.rsplit('/').next().and_then(|part| Motion::of(site, part)) {
                    moves.insert((site.to_string(), i), m);
                }
            }
            let made = parts.standard(kit, name, plain);
            if ["club_", "putter_", "flagstick"].iter().any(|n| site.starts_with(n)) {
                models.insert(format!("{site}{LEFT}"), inside_out(&made, plain));
            }
            models.insert(site.to_string(), made);
        }
        Self { models, moves, flows: Flows::new(flow), plain: self::plain(q) }
    }

    pub fn parts(&self, name: &str) -> Option<&Made> {
        self.models.get(name)
    }

    pub fn put(&self, commands: &mut Commands, parent: Entity, name: &str, at: Transform) -> Option<Entity> {
        self.set(commands, parent, name, at, false, false)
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
    ) -> Option<Entity> {
        let made = self.models.get(name)?;
        let plain = format!("{name}_lod1");
        let far = self.models.get(&plain);
        let e = commands.spawn((at, Visibility::default(), Name::new(name.to_string()), ChildOf(parent))).id();
        let near = far.map(|_| VisibilityRange::abrupt(0.0, self.plain));
        let sets = [(name, Some(made), near), (&plain, far, Some(VisibilityRange::abrupt(self.plain, f32::MAX)))];
        for (own, made, range) in sets {
            for (i, (mesh, mat, t)) in made.into_iter().flatten().enumerate() {
                let mut part = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *t, ChildOf(e)));
                if shows {
                    part.insert(mirrored());
                }
                if floats {
                    part.insert(NotShadowCaster);
                }
                if let Some(r) = &range {
                    part.insert(r.clone());
                }
                if let Some(m) = self.moves.get(&(own.to_string(), i)) {
                    moving::stir(&mut part, *m, *t, &self.flows);
                }
            }
        }
        Some(e)
    }

    pub fn build(&self, commands: &mut Commands, root: Entity, map: &HoleMap) {
        // Phones leave out every third house.
        let lean = crate::bundle::lean();
        let homes = map.homes.iter().enumerate().filter(|(i, _)| !lean || i % 3 < 2).map(|h| h.1);
        for (name, at, turn, scale) in map.sites.iter().filter(|s| !is_town(&s.0)).chain(homes) {
            let place = Transform {
                translation: at.as_vec3(),
                // Models face +z, headings are measured from -z.
                rotation: Quat::from_rotation_y(std::f32::consts::PI - *turn as f32),
                scale: Vec3::splat(*scale as f32),
            };
            let moves = super::life::afloat(name, place, map);
            let floats = moves.as_ref().is_some_and(|a| a.floats());
            let Some(e) = self.set(commands, root, model(name), place, true, floats) else {
                debug!("no model for {name}");
                continue;
            };
            if let Some(a) = moves {
                commands.entity(e).try_insert(a);
            }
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
    }
}
