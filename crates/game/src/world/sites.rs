// SPDX-License-Identifier: Apache-2.0
//! Buildings, boats and other set pieces.

use super::kit::{Kit, Parts};
use bevy::{camera::visibility::VisibilityRange, platform::collections::HashMap, prelude::*};
use fairwhirl_content::HoleMap;

pub type Made = Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)>;

/// Metres from which a building with a plainer version shows that one.
const PLAIN: f32 = 140.0;

#[derive(Resource, Default)]
pub struct Yard {
    models: HashMap<String, Made>,
}

/// Names used by courses that differ from the file.
fn file_name(site: &str) -> &str {
    match site {
        "wall" => "drywall_4m",
        "cart" => "golf_cart",
        "sailboat_a" => "sailboat_sloop",
        "sailboat_b" => "sailboat_dinghy",
        "yacht" => "motor_yacht",
        s => s,
    }
}

impl Yard {
    pub fn new(kit: &Kit, parts: &Parts, plain: &mut Assets<StandardMaterial>) -> Self {
        let mut models = HashMap::default();
        for name in kit.models.keys().filter(|n| !n.starts_with("plants/")) {
            models.insert(name.rsplit('/').next().unwrap_or(name).to_string(), parts.standard(kit, name, plain));
        }
        Self { models }
    }

    pub fn has(&self, name: &str) -> bool {
        self.models.contains_key(name)
    }

    pub fn parts(&self, name: &str) -> Option<&Made> {
        self.models.get(name)
    }

    pub fn put(&self, commands: &mut Commands, parent: Entity, name: &str, at: Transform) -> Option<Entity> {
        let made = self.models.get(name)?;
        let far = self.models.get(&format!("{name}_lod1"));
        let e = commands.spawn((at, Visibility::default(), Name::new(name.to_string()), ChildOf(parent))).id();
        for (mesh, mat, t) in made {
            let mut part = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *t, ChildOf(e)));
            if far.is_some() {
                part.insert(VisibilityRange::abrupt(0.0, PLAIN));
            }
        }
        for (mesh, mat, t) in far.into_iter().flatten() {
            let range = VisibilityRange::abrupt(PLAIN, f32::MAX);
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *t, range, ChildOf(e)));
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
            let Some(e) = self.put(commands, root, file_name(name), place) else {
                debug!("no model for {name}");
                continue;
            };
            if let Some(a) = super::life::afloat(name, place, map) {
                commands.entity(e).insert(a);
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
