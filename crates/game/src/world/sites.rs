// SPDX-License-Identifier: Apache-2.0
//! Buildings, boats and other set pieces.

use super::{
    kit::{Kit, Parts},
    moving::{self, FlowMaterial, Flows, Motion},
    water::mirrored,
};
use crate::quality::{Quality, Tier};
use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use fairwhirl_content::{HoleMap, course::file_name};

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
            models.insert(site.to_string(), parts.standard(kit, name, plain));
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
        for (name, at, turn, scale) in &map.sites {
            let place = Transform {
                translation: at.as_vec3(),
                // Models face +z, headings are measured from -z.
                rotation: Quat::from_rotation_y(std::f32::consts::PI - *turn as f32),
                scale: Vec3::splat(*scale as f32),
            };
            let moves = super::life::afloat(name, place, map);
            let floats = moves.as_ref().is_some_and(|a| a.floats());
            let Some(e) = self.set(commands, root, file_name(name), place, true, floats) else {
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
