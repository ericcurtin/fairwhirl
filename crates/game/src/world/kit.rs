// SPDX-License-Identifier: Apache-2.0
//! Models from the bundle and their parts.

use crate::quality::{Quality, Tier};
use bevy::{
    ecs::system::SystemParam,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    pbr::ExtendedMaterial,
    platform::collections::HashMap,
    prelude::*,
};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

/// Loaded models by name, such as `plants/pine_a`.
#[derive(Resource, Default)]
pub struct Kit {
    pub models: HashMap<String, Handle<Gltf>>,
    /// Golfers and caddies come when they are asked for. The last ones stay.
    guests: Mutex<Vec<(String, Handle<Gltf>)>>,
    /// How many of them a round needs at once.
    seats: AtomicUsize,
    /// Whether a phone shows whole models and not those with fewer faces.
    full: bool,
    /// Whether there is no memory left to have both for a moment.
    pub stay: bool,
}

/// The assets once more. Models that are asked for this way have all of their faces, see `few.rs`.
pub const FULL: &str = "full";

fn file(name: &str, full: bool) -> String {
    if full { format!("{FULL}://{name}.glb") } else { format!("{name}.glb") }
}

/// Two outfits for each of four players, and their caddies.
pub fn guests() -> usize {
    if crate::bundle::lean() { 8 } else { 12 }
}

/// What somebody is built from. Whoever stands somewhere keeps the whole model: if it were let go and read once more,
/// the engine would build the body anew, with bones that nobody moves.
#[derive(Bundle, Clone)]
pub struct Body(WorldAssetRoot, Whole);

#[derive(Component, Clone)]
struct Whole(#[expect(dead_code, reason = "it is only held")] Handle<Gltf>);

/// Whether a person can be shown.
pub enum Person {
    Here(Body),
    Coming,
    Unknown,
}

impl Person {
    pub fn here(self) -> Option<Body> {
        if let Self::Here(h) = self { Some(h) } else { None }
    }
}

#[derive(Clone)]
pub struct Piece {
    /// Names from the root down, joined with `/`.
    pub path: String,
    pub mesh: Handle<Mesh>,
    pub material: Option<Handle<GltfMaterial>>,
    pub place: Mat4,
}

/// Everybody who comes to watch.
pub fn spectators() -> Vec<String> {
    crate::bundle::list("people", ".glb").into_iter().filter(|f| f.contains("/fan_") || f.contains("/guest_")).collect()
}

impl Kit {
    /// The model of a person, loaded on the first call.
    pub fn person(&self, server: &AssetServer, gltfs: &Assets<Gltf>, id: &str) -> Person {
        let name = format!("people/{id}");
        let model = self.models.get(&name).cloned().unwrap_or_else(|| {
            let mut g = self.guests.lock().unwrap_or_else(|e| e.into_inner());
            let known = g.iter().position(|(n, _)| *n == name).map(|i| g.remove(i));
            let guest = known.unwrap_or_else(|| (name.clone(), server.load(file(&name, self.full))));
            let h = guest.1.clone();
            g.insert(0, guest);
            g.truncate(guests().max(self.seats.load(Relaxed)));
            h
        });
        match server.recursive_dependency_load_state(&model) {
            s if s.is_loaded() => match gltfs.get(&model).and_then(|g| g.default_scene.clone()) {
                Some(scene) => Person::Here(Body(WorldAssetRoot(scene), Whole(model))),
                None => Person::Unknown,
            },
            s if s.is_failed() => Person::Unknown,
            _ => Person::Coming,
        }
    }
    /// Makes room for everybody in a round. With too little they would push each other out and never all be here.
    pub fn seat(&self, many: usize) {
        self.seats.store(many, Relaxed);
    }
    fn wants(q: &Quality) -> bool {
        crate::bundle::phone() && q.tier >= Tier::Medium
    }
    /// Whether these are the models for this quality.
    pub fn fits(&self, q: &Quality) -> bool {
        self.full == Self::wants(q) || self.stay
    }
    /// Lets go of all models and takes other ones from now on.
    pub fn follow(&mut self, q: &Quality) {
        self.full = Self::wants(q);
        self.models.clear();
        self.dismiss();
    }
    /// Lets go of the people who are not on the screen.
    pub fn dismiss(&mut self) {
        self.guests.get_mut().unwrap_or_else(|e| e.into_inner()).clear();
    }
    pub fn load_crowd(&mut self, server: &AssetServer) {
        for f in spectators() {
            let name = f.trim_end_matches(".glb").to_string();
            let from = file(&name, self.full);
            self.models.entry(name).or_insert_with(|| server.load(from));
        }
    }
    pub fn is_full(&self) -> bool {
        self.full
    }
    /// Keeps exactly the models of `names` besides the people, and asks for those that are new.
    /// Returns whether anything changed.
    pub fn stock(&mut self, server: &AssetServer, names: &std::collections::BTreeSet<String>) -> bool {
        let before = self.models.len();
        self.models.retain(|n, _| n.starts_with("people/") || names.contains(n));
        let mut changed = self.models.len() != before;
        for n in names {
            if !self.models.contains_key(n) {
                self.models.insert(n.clone(), server.load(file(n, self.full)));
                changed = true;
            }
        }
        changed
    }
    /// How many of the models are here, 0 to 1.
    pub fn share(&self, server: &AssetServer) -> f32 {
        let here = self.models.values().filter(|h| server.is_loaded_with_dependencies(*h)).count();
        here as f32 / self.models.len().max(1) as f32
    }
    pub fn loaded(&self, server: &AssetServer) -> bool {
        self.models.values().all(|h| {
            let s = server.recursive_dependency_load_state(h);
            s.is_loaded() || s.is_failed()
        })
    }
    /// Names in a folder that start with a word, in order.
    pub fn named(&self, start: &str) -> Vec<String> {
        let own = |n: &str| n.strip_prefix(start).is_some_and(|r| r.is_empty() || r.starts_with('_'));
        let mut v: Vec<_> = self.models.keys().filter(|n| own(n)).cloned().collect();
        v.sort();
        v
    }
}

pub fn pieces(gltf: &Gltf, nodes: &Assets<GltfNode>, meshes: &Assets<GltfMesh>) -> Vec<Piece> {
    let mut inner = std::collections::HashSet::new();
    for n in gltf.nodes.iter().filter_map(|h| nodes.get(h)) {
        inner.extend(n.children.iter().map(|c| c.id()));
    }
    let mut out = Vec::new();
    let mut todo: Vec<_> =
        gltf.nodes.iter().filter(|h| !inner.contains(&h.id())).map(|h| (h.clone(), Mat4::IDENTITY, String::new())).collect();
    while let Some((h, above, path)) = todo.pop() {
        let Some(n) = nodes.get(&h) else { continue };
        let place = above * n.transform.to_matrix();
        let path = format!("{path}/{}", n.name);
        if let Some(m) = n.mesh.as_ref().and_then(|m| meshes.get(m)) {
            for p in &m.primitives {
                out.push(Piece { path: path.clone(), mesh: p.mesh.clone(), material: p.material.clone(), place });
            }
        }
        todo.extend(n.children.iter().map(|c| (c.clone(), place, path.clone())));
    }
    out
}

pub type FoliageMaterial = ExtendedMaterial<StandardMaterial, super::plants::FoliageExt>;

/// Read access to the inside of loaded models.
#[derive(SystemParam)]
pub struct Parts<'w> {
    pub gltfs: Res<'w, Assets<Gltf>>,
    pub nodes: Res<'w, Assets<GltfNode>>,
    pub gmeshes: Res<'w, Assets<GltfMesh>>,
    pub gmats: Res<'w, Assets<GltfMaterial>>,
    pub meshes: Res<'w, Assets<Mesh>>,
}

impl Parts<'_> {
    pub fn of(&self, kit: &Kit, name: &str) -> Vec<Piece> {
        let g = kit.models.get(name).and_then(|h| self.gltfs.get(h));
        g.map(|g| pieces(g, &self.nodes, &self.gmeshes)).unwrap_or_default()
    }

    /// Pieces with engine materials.
    pub fn standard(
        &self,
        pieces: Vec<Piece>,
        plain: &mut Assets<StandardMaterial>,
    ) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
        let mut done: HashMap<AssetId<GltfMaterial>, Handle<StandardMaterial>> = default();
        pieces
            .into_iter()
            .map(|p| {
                let mat = match p.material.as_ref().and_then(|h| Some((h.id(), self.gmats.get(h)?))) {
                    Some((id, m)) => done.entry(id).or_insert_with(|| plain.add(engine_material(m))).clone(),
                    None => plain.add(StandardMaterial::default()),
                };
                (p.mesh, mat, Transform::from_matrix(p.place))
            })
            .collect()
    }
}

pub fn engine_material(m: &GltfMaterial) -> StandardMaterial {
    let mut s = bevy::pbr::gltf::standard_material_from_gltf_material(m);
    if matches!(s.alpha_mode, AlphaMode::Mask(_)) {
        s.cull_mode = None;
    }
    s
}
